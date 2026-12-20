// SPDX-License-Identifier: GPL-3.0-or-later
// Include after the 4PlayersCoop 1.1.0 coop_menu declarations. Simulation
// thread only. Input is a local snapshot from A3, never a network command.
#pragma once
#include <array>
#include <cmath>
#include <cstdint>
#include <optional>
#include <type_traits>

namespace c22 {
using Session = std::uint8_t;
using Lease = std::uint64_t;
using State = coop_menu::SlotState;
struct Pose {
    std::array<float, 3> pos; // m
    float heading, speed;     // rad, m/s
    std::uint8_t actor, gait;
};
struct Capture {
    std::array<float, 3> pos;
    float forward_x, forward_y, speed;
    std::uint8_t gait;
};
struct Local { Session participant; Pose pose; };
struct Slot {
    State state;
    Lease lease; // private to host, permanently unique per accepted spawn
    bool owned;  // checked again by the host just before mutation
};
enum class Result { Empty, Requested, Waiting, Applied, Removing, Blocked };

inline bool valid(const Pose& p) {
    return std::abs(p.pos[0]) <= 100000 && std::abs(p.pos[1]) <= 100000
        && std::abs(p.pos[2]) <= 10000 && std::abs(p.heading) <= 7
        && p.speed >= 0 && p.speed <= 100 && p.gait <= 3;
}

class Adapter {
    struct Link { Lease lease = 0; bool retire = false, removing = false; };
    Session local;
    std::array<Link, 3> links{};
public:
    explicit Adapter(Session who) : local(who) {}
    Adapter(const Adapter&) = delete;
    Adapter& operator=(const Adapter&) = delete;

    template<class Host>
    std::optional<Local> read(Host& host) const {
        if (local >= 4 || !host.isolated()) return {};
        auto s = host.read_local_on_foot();
        if (!s || !std::isfinite(s->forward_x) || !std::isfinite(s->forward_y)
            || std::hypot(s->forward_x, s->forward_y) < 0.0001f) return {};
        Pose p{s->pos, std::atan2(-s->forward_x, s->forward_y), s->speed, 0, s->gait};
        if (!valid(p)) return {};
        return Local{local, p};
    }

    // Call once per local simulation tick for each admitted peer. On leave,
    // stale pose or transition, keep polling with nullopt through Empty.
    // The host binds a lease to the exact spawn task, not just its slot.
    template<class Host>
    Result tick(Host& host, Session peer, std::optional<Pose> pose) {
        if (local >= 4 || peer >= 4 || peer == local) return Result::Blocked;
        const auto role = peer < local ? peer + 1 : peer;
        if (pose && (pose->actor != role || !valid(*pose))) return Result::Blocked;
        const auto slot = static_cast<std::size_t>(role - 1);
        auto& link = links[slot];
        if (link.lease && !pose) link.retire = true;
        if (!host.isolated()) return Result::Blocked;
        const Slot current = host.inspect(slot);
        if (!link.lease) {
            if (current.state != State::Empty || current.lease) return Result::Blocked;
            if (!pose) return Result::Empty;
            static_assert(std::is_same_v<decltype(host.request_create(slot)), Lease>,
                "A boolean spawn request cannot identify the resulting auxiliary");
            link.lease = host.request_create(slot);
            return link.lease ? Result::Requested : Result::Blocked;
        }
        if (current.state == State::Empty && current.lease == 0) {
            // Host must explicitly confirm that no late creation can survive.
            if (!host.retired(slot, link.lease)) return Result::Waiting;
            link = {};
            return Result::Empty;
        }
        if (current.lease != link.lease) return Result::Blocked;
        switch (current.state) {
        case State::Waiting:
        case State::Creating:
        case State::Removing: return Result::Waiting;
        case State::Dead: link.retire = true; break;
        case State::Active: break;
        default: return Result::Blocked;
        }
        if (link.removing) return Result::Waiting;
        if (!current.owned) return Result::Blocked;
        if (link.retire) {
            if (!host.request_remove(slot, link.lease)) return Result::Blocked;
            link.removing = true;
            return Result::Removing;
        }
        return pose && host.apply_owned(slot, link.lease, *pose)
            ? Result::Applied : Result::Blocked;
    }
};
} // namespace c22
