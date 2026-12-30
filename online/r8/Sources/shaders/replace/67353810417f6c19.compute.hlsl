// 67353810417f6c19, compute: CS_CalcRTClassificationListCounts (cascadeshadows_classify).
// Counts, per group of 1024 of the screen's 16 x 16 tiles, how many go to each of the 25 lists of the sun shadows'
// ray traced tiles. HNH.
//
// Why: the translation makes thread 0 clear 800 group-shared dwords two at a time, each pair behind a barrier of the
// whole group (a console wave of 64 is two host waves here, and it orders every access it does not know to be one
// lane's): 410 barriers, 135 us on an RTX 5080 whatever the tiles, where the work itself is a few us.
//
// How: the form VODKA wrote for its twin, CS_CalcRasterClassificationListCounts (eae3498e6553afa8.compute.hlsl), which
// differs only by the classes: a histogram of 25 dwords, one add per host wave and class, two barriers. The numbers
// written are the translation's, bit for bit, whatever the numbering of the threads: they are counts of the group.
//
// Interface (the translation's): b0 space0 user data (dword 4 table 0, dword 5 table 1, dword 6 the first group);
// t252, t253 space1; from the heap: table 1 +0x60 the constants, +0x0 the screen's size at bytes 68 and 72, +0x40 the
// counts written (100 bytes a group); table 0 +0x780 the tiles' words, element 2 * count + tile, read as
// RWBuffer<float4> as the translation types it (read as R32_UINT they lose the shadows on an RTX 5060:
// `by_hash.rs`, `classifier_uint`).

cbuffer UserData : register(b0, space0)
{
    uint4 ud[2];
};

ByteAddressBuffer t_tables : register(t252, space1);
ByteAddressBuffer t_shifts : register(t253, space1);

static const uint HEAP_VIEW_SLOT = 606783u;
static const uint NULL_VIEW_SLOT = 999999u;
static const uint SHIFT_MAX_SLOT = 2097151u;
static const uint RAW_MAX_OFFSET = 2147483584u;

uint table_word(uint table_base, uint byte_off)
{
    return t_tables.Load(((table_base + byte_off) >> 5u) << 2u);
}

ByteAddressBuffer open_cbv(uint table_base, uint byte_off, out uint base_off)
{
    uint w = table_word(table_base, byte_off);
    bool hi = (w >> 31u) != 0u;
    base_off = hi ? (w << 4u) : 0u;
    uint slot = min(hi ? HEAP_VIEW_SLOT : w, NULL_VIEW_SLOT);
    ByteAddressBuffer buf = ResourceDescriptorHeap[slot];
    return buf;
}

ByteAddressBuffer open_raw(uint table_base, uint byte_off, out uint base_off)
{
    uint w = table_word(table_base, byte_off);
    bool hi = (w >> 31u) != 0u;
    base_off = hi ? (w << 4u) : t_shifts.Load(min(w, SHIFT_MAX_SLOT) << 2u);
    uint slot = min(hi ? HEAP_VIEW_SLOT : w, NULL_VIEW_SLOT);
    ByteAddressBuffer buf = ResourceDescriptorHeap[slot];
    return buf;
}

RWByteAddressBuffer open_rw_raw(uint table_base, uint byte_off, out uint base_off)
{
    uint w = table_word(table_base, byte_off);
    bool hi = (w >> 31u) != 0u;
    base_off = hi ? (w << 4u) : t_shifts.Load(min(w, SHIFT_MAX_SLOT) << 2u);
    uint slot = min(w, NULL_VIEW_SLOT);
    RWByteAddressBuffer buf = ResourceDescriptorHeap[slot];
    return buf;
}

uint raw_off(uint base_off, uint off)
{
    uint sum = base_off + off;
    return min((sum < base_off) ? off : sum, RAW_MAX_OFFSET);
}

groupshared uint g_counts[25];
groupshared uint g_tid0_valid;

[WaveSize(32)]
[numthreads(1024, 1, 1)]
void main(uint3 gid : SV_GroupID, uint tid : SV_GroupIndex)
{
    const uint groupId = gid.x + ud[1].z;
    const uint tab0    = ud[1].x;
    const uint tab1    = ud[1].y;

    // Load uniform dispatch constants (flags, totalTiles, tilesX).
    uint cbBase;
    ByteAddressBuffer cb = open_cbv(tab1, 96u, cbBase);
    uint3 c0 = cb.Load3(cbBase);
    const uint flags      = c0.x;
    const uint totalTiles = c0.y;
    const uint tilesX     = max(c0.z, 1u);

    // Uniform early-out if the entire 1024-tile group is beyond totalTiles.
    if ((groupId << 10u) >= totalTiles)
    {
        return;
    }

    // Parallel clear of the 25-bin groupshared histogram.
    if (tid < 25u)
    {
        g_counts[tid] = 0u;
    }

    uint dimBase;
    ByteAddressBuffer dimBuf = open_raw(tab1, 0u, dimBase);
    float2 screenSize = asfloat(dimBuf.Load2(raw_off(dimBase, 68u)));

    const uint tileIdx = (groupId << 10u) + tid;
    const uint tileY   = tileIdx / tilesX;
    const uint tileX   = tileIdx - tileY * tilesX;

    const bool valid =
        (tileIdx < totalTiles) &&
        (screenSize.x > (float)(tileX << 4u)) &&
        (screenSize.y > (float)(tileY << 4u));

    if (tid == 0u)
    {
        g_tid0_valid = valid ? 1u : 0u;
    }

    // Classify this tile into up to two bins (0..15 and 18..21).
    uint mask = 0u;
    if (valid)
    {
        uint classSlot = min(table_word(tab0, 1920u), NULL_VIEW_SLOT);
        RWBuffer<float4> classBuf = ResourceDescriptorHeap[classSlot];
        uint bufIdx = min((totalTiles << 1u) + tileIdx, 134217727u);
        uint val = asuint(classBuf[bufIdx].x);

        const uint word = val;
        if ((word & 1u) != 0u)
        {
            // Its class, one of 0, 1, 4, 6-10, 13, 15-17, from bits 1, 10, 11 and 15 of the word; and how many rays it
            // takes, class 22 + n: n from bits 22-23 of the constants' first dword, one less (0 at the least) with bit 6
            // of the word and bit 18 of that dword, and with bit 7 of that dword raised by the word's bits 4 and 5, 2 at
            // the most. n can be 3 (class 25), which no list has: the console's loops stop at 25 classes.
            const bool b10 = ((word >> 10u) & 1u) != 0u;
            const bool b11 = ((word >> 11u) & 1u) != 0u;
            const bool b15 = ((word >> 15u) & 1u) != 0u;
            uint base;
            if ((word & 2u) != 0u)
                base = (b11 ? 9u : 0u) + (b10 ? 4u : 0u);
            else if (b15)
                base = (b11 ? 16u : 7u) + (b10 ? 1u : 0u);
            else
                base = b11 ? (b10 ? 15u : 10u) : (b10 ? 6u : 1u);
            const uint asked = (flags >> 22u) & 3u;
            uint rays = asked;
            if (((word >> 6u) & 1u) != 0u && ((flags >> 18u) & 1u) != 0u)
                rays = (asked == 0u) ? 0u : (asked - 1u);
            if (((flags >> 7u) & 1u) != 0u)
                rays = min(2u, ((word >> 4u) & 1u) + ((word >> 5u) & 1u) + rays);
            mask = ((1u << base) | (1u << (22u + rays))) & 0x1FFFFFFu;
        }
    }

    GroupMemoryBarrierWithGroupSync();

    // Sparse wave-level ballot reduction: iterate ONLY over bins active in this 32-lane wave.
    uint waveMask = WaveActiveBitOr(mask);
    while (waveMask != 0u)
    {
        uint bin = firstbitlow(waveMask);
        waveMask &= waveMask - 1u;
        uint cnt = WaveActiveCountBits((mask & (1u << bin)) != 0u);
        if (WaveIsFirstLane())
        {
            InterlockedAdd(g_counts[bin], cnt);
        }
    }

    GroupMemoryBarrierWithGroupSync();

    // Coalesced 25-thread parallel write of the group's 25 bin counts.
    if (tid < 25u && g_tid0_valid != 0u)
    {
        uint outBase;
        RWByteAddressBuffer outBuf = open_rw_raw(tab1, 64u, outBase);
        uint byteOff = groupId * 100u + (tid << 2u);
        outBuf.Store(raw_off(outBase, byteOff), g_counts[tid]);
    }
}
