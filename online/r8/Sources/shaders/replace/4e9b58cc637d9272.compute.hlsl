// 4e9b58cc637d9272, compute: CS_WriteRTClassificationResults (cascadeshadows_classify).
// Writes the screen's 16 x 16 tiles into the 25 lists of the sun shadows' ray traced tiles, 1024 tiles a group. HNH.
//
// Why: as 67353810417f6c19.compute.hlsl: 410 barriers in the translation, 144 us on an RTX 5080 whatever the tiles.
//
// How: the form VODKA wrote for its twin, CS_WriteRasterClassificationResults (b8f3f7979d6bbc50.compute.hlsl), whose
// header gives each step, the bounds kept and what is not established; the addresses in the comments below are that
// twin's. Two things differ in the console's programs: the classes (below, as in 67353810417f6c19.compute.hlsl), and
// this one has no early end for a console wave with no live lane, which the twin's rewriting does not have either.
// The lists are written in the translation's order, bit for bit.
//
// Interface: the translation's, as its twin's.

cbuffer UserData : register(b0, space0) { uint4 ud[2]; };   // ud[1].x table 0 (dword 4), .y table 1 (dword 5), .z Other(260)

ByteAddressBuffer table_lists : register(t252, space1);
ByteAddressBuffer view_shifts : register(t253, space1);

static const uint NULL_SLOT = 999999u;
static const uint HEAP_VIEW_SLOT = 606783u;
static const uint MAX_BYTE = 2147483584u;
static const uint MAX_ELEMENT = 134217727u;

// The console's group-shared dwords: 0..799 the counts, dword c * 32 + w for class c and console wave w
// (0xf90, 0x1000), then their exclusive sums over the waves (0x101c); 800..824 the group's first element per
// class (0x1048, offset 3200). 928: the translation's count of the group's host waves.
groupshared uint lds[929];
// Per host wave h (0..31): dwords h * 26 + c its count of lanes in class c, h * 26 + 25 whether it has a live
// lane; written before the barrier 0xf34, read after it by the other host wave of the console wave.
groupshared uint xch[32 * 26];

// The heap slot of the list entry for byte b of a table (its user-data dword's value).
uint list_word(uint table, uint b) { return table_lists.Load(((table + b) >> 5u) << 2u); }
// The first byte of the title's raw view in the list entry e: from the heap's start, in 16 bytes, where the entry is one
// of the whole heap's view (bit 31), else the bytes the view at that slot begins before the title's.
uint view_first(uint e) { return (e >> 31u) != 0u ? (e << 4u) : view_shifts.Load(min(e, 2097151u) << 2u); }
// The slot of a view that is read.
uint read_slot(uint e) { return min((e >> 31u) != 0u ? HEAP_VIEW_SLOT : e, NULL_SLOT); }

// n / d and n % d as the console divides (0x50-0xc4): the reciprocal of d scaled (0x50-0x64), one step
// (0x6c-0x74), the quotient (0x78) and two corrections (0x98-0xc4).
void divide(uint n, uint d, out uint q, out uint r)
{
    float rd = 1.0f / float(d);
    float rds = 4294966784.0f * rd;
    uint e = uint(rds);
    q = uint((uint64_t(n) * uint64_t(e + uint((uint64_t(e) * uint64_t((0u - d) * e)) >> 32ull))) >> 32ull);
    r = n - q * d;
    if (d <= r) { r -= d; q += 1u; }
    if (d <= r) { r -= d; q += 1u; }
}

[numthreads(1024, 1, 1)]
[WaveSize(32)]
void main(uint3 group_id : SV_GroupID)
{
    uint4 u = ud[1u];
    uint table0 = u.x;
    uint table1 = u.y;
    uint group = group_id.x + u.z;              // s6

    // The translation's numbering of the console's threads: host wave by host wave, in the order they come.
    lds[928u] = 0u;
    GroupMemoryBarrierWithGroupSync();
    uint first;
    InterlockedAdd(lds[928u], (WaveGetLaneIndex() == 0u) ? 32u : 0u, first);
    uint t = (WaveReadLaneFirst(first) + WaveGetLaneIndex()) % 1024u;   // v0
    uint lane = WaveGetLaneIndex();
    uint host_wave = t >> 5u;                   // 0..31
    uint w = t >> 6u;                           // the console wave, 0..15 (0xf38)
    bool upper = (host_wave & 1u) != 0u;        // the console wave's lanes 32..63

    uint gid = (group << 10u) + t;              // 0x24

    // 0x2c-0x44: table 1 +0x60, constants: s8 = .x, s9 = .y (the count), s10 = .z (tiles in a row).
    uint ce = list_word(table1, 96u);
    bool ce_heap = (ce >> 31u) != 0u;
    ByteAddressBuffer cv = ResourceDescriptorHeap[min(ce_heap ? HEAP_VIEW_SLOT : ce, NULL_SLOT)];
    uint4 k = cv.Load4(min(ce_heap ? (ce << 4u) : 0u, MAX_BYTE));
    uint count = k.y;
    uint width = k.z;
    // 0x38: table 0 +0x780, the typed buffer read at 0x124 and written at 0x10f4.
    RWBuffer<float4> words = ResourceDescriptorHeap[min(list_word(table0, 1920u), NULL_SLOT)];

    uint x, y;
    divide(gid, width, y, x);                   // v1 = x, v2 = y

    // 0x80, 0xa4, 0xdc-0xf8: table 1 +0x0, the floats at bytes 68 and 72.
    uint se = list_word(table1, 0u);
    uint ss = view_first(se);
    ByteAddressBuffer sv = ResourceDescriptorHeap[read_slot(se)];
    float edge_x = asfloat(sv.Load(68u + ss));
    float edge_y = asfloat(sv.Load(72u + ss));
    bool in_x = edge_x > float(x << 4u);
    bool in_y = edge_y > float(y << 4u);

    // 0xfc-0x130: a thread inside both and below the count reads its word, element 2 s9 + gid of table 0
    // +0x780's typed buffer; it alone is live after 0x130 (the others are never in EXEC again).
    bool live = false;
    uint word = 0u;
    if (in_x && in_y && gid < count)
    {
        word = asuint(words[min((count << 1u) + gid, MAX_ELEMENT)].x);
        live = true;
    }

    // Thread 0's test (0xfc-0x130 for gid = s6 << 10), which every thread makes for itself: thread 0 alone
    // clears the counts (0x28c-0xf2c) and makes their sums (0xfc0-0x1050), and only when it is live.
    uint x0, y0;
    divide(group << 10u, width, y0, x0);
    bool live0 = edge_x > float(x0 << 4u) && edge_y > float(y0 << 4u) && (group << 10u) < count;

    // 0x138-0x280: its classes, at most two, as a mask.
    uint mask = 0u;
    if (live && (word & 1u) != 0u)
    {
        const uint flags = k.x;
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

    // 0xf3c-0xfb4, the counts: per class, each host wave's count of its live lanes in the class and, per
    // lane, of those below it; the console's are over its wave of 64, the two host waves of it together.
    uint below[25];
    uint live_lanes = WaveActiveBallot(live).x;
    [unroll]
    for (uint c = 0u; c < 25u; c += 1u)         // 0xfb0
    {
        bool in_c = live && (mask & (1u << c)) != 0u;
        below[c] = WavePrefixCountBits(in_c);
        uint n = WaveActiveCountBits(in_c);
        if (lane == 0u)
            xch[host_wave * 26u + c] = n;
    }
    if (lane == 0u)
        xch[host_wave * 26u + 25u] = (live_lanes != 0u) ? 1u : 0u;

    // 0x28c-0xf2c: the counts cleared, dwords 0 to 799, when thread 0 is live.
    if (live0 && t < 800u)
        lds[t] = 0u;
    GroupMemoryBarrierWithGroupSync();          // 0xf34

    // 0xf6c-0xf9c: the first live lane of the console wave writes its count per class.
    uint lower_wave = (host_wave & ~1u) * 26u;
    uint upper_wave = lower_wave + 26u;
    bool writer = live && lane == firstbitlow(live_lanes) && (!upper || xch[lower_wave + 25u] == 0u);
    if (writer)
    {
        [unroll]
        for (uint c = 0u; c < 25u; c += 1u)
            lds[(w + (c << 5u))] = xch[lower_wave + c] + xch[upper_wave + c];
    }
    GroupMemoryBarrierWithGroupSync();          // 0xfbc

    // 0xfc0-0x1050, when thread 0 is live, class c by thread c: the counts made exclusive sums over the 16
    // waves (0xffc), and the group's first element, the dword at element s6, byte 4 c of table 1 +0x40 (its
    // stride 100; descriptor 0xfc8, load 0x1038).
    if (live0 && t < 25u)
    {
        uint c = t;
        uint sum = 0u;
        [unroll]
        for (uint v = 0u; v < 16u; v += 1u)
        {
            uint at = v + (c << 5u);
            uint n = lds[at];
            lds[at] = sum;
            sum += n;
        }
        uint be = list_word(table1, 64u);
        uint bs = view_first(be);
        RWByteAddressBuffer bv = ResourceDescriptorHeap[min(be, NULL_SLOT)];
        uint off = group * 100u + (c << 2u);
        uint off_s = off + bs;
        lds[800u + c] = bv.Load(min(off_s < bs ? off : off_s, MAX_BYTE));
    }
    GroupMemoryBarrierWithGroupSync();          // 0x105c

    // 0x1060-0x110c: per class of the thread, its element: the class's first, dword 2 c of table 1 +0x20
    // (stride 8; descriptor 0x1060, load 0x10b8), plus the group's, the wave's and the lane's; there the word
    // (y << 8) | x | (word << 16), in the four components of table 0 +0x780's typed buffer.
    if (live)
    {
        uint fe = list_word(table1, 32u);
        uint fs = view_first(fe);
        RWByteAddressBuffer fv = ResourceDescriptorHeap[min(fe, NULL_SLOT)];
        uint value = (y << 8u) | x | (word << 16u);
        [unroll]
        for (uint c = 0u; c < 25u; c += 1u)     // 0x1108
        {
            if ((mask & (1u << c)) != 0u)
            {
                uint first_c = fv.Load((c << 3u) + fs);
                uint in_wave = below[c] + (upper ? xch[lower_wave + c] : 0u);
                uint at = first_c + lds[800u + c] + lds[w + (c << 5u)] + in_wave;
                words[min(at, MAX_ELEMENT)] = asfloat(uint4(value, value, value, value));
            }
        }
    }
}
