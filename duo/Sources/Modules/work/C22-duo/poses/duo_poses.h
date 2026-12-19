// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct DuoPose {
    float pos[3], heading, speed; /* metres, radians, metres per second */
    uint8_t actor, gait;         /* 0 local, 1 remote; gait 0..3 */
} DuoPose;
typedef struct DuoPoses DuoPoses;
enum { DUO_BYTES=58, DUO_ERROR=-1, DUO_NONE=0, DUO_OK=1, DUO_DISCONNECTED=2 };

/* Single simulation thread. Session and epoch must come from the already
   authenticated channel, never from the received pose itself. Use a single
   monotonic local clock in microseconds. Buffers must not overlap. */
DuoPoses* duo_poses_new(uint8_t local, uint32_t session, uint64_t epoch);
/* Call before sampling. NULL local means unavailable. Only DUO_OK writes out58.
   No action on DUO_NONE. Never hand a camera, menu or controller to the link. */
int32_t duo_poses_send(DuoPoses*, const DuoPose* local, uint64_t now_us, uint8_t* out58);
int32_t duo_poses_receive(DuoPoses*, uint8_t bound_peer, const uint8_t* data,
                          size_t n, uint64_t now_us);
/* Only DUO_OK writes out. Any other status requests retirement of the
   auxiliary. DUO_DISCONNECTED also indicates the end of the session. */
int32_t duo_poses_sample(const DuoPoses*, uint64_t now_us, DuoPose* out);
void duo_poses_disconnect(DuoPoses*);
int32_t duo_poses_restart(DuoPoses*, uint32_t session, uint64_t epoch);
void duo_poses_free(DuoPoses*);

#ifdef __cplusplus
}
static_assert(sizeof(DuoPose) == 24 && offsetof(DuoPose, actor) == 20
              && offsetof(DuoPose,gait) == 21, "DuoPose ABI");
#endif
