// SPDX-License-Identifier: GPL-3.0-or-later
#include "hnh_host.h"

#include "shvi/shvi.h"

#include <algorithm>
#include <atomic>
#include <cstring>
#include <deque>
#include <mutex>
#include <string>

namespace shvi::hnh {
namespace {
Host g_host{};
std::atomic<bool> g_present{false};
std::mutex g_verrou;
std::deque<std::string> g_ordres;
}  // namespace

int SetHost(const Host* host) {
    if (!host || !host->panel) return SHVI_E_INVALID_ARG;
    if (host->struct_size < sizeof(Host) || host->version < kPanneau || host->version > kFenetre) return SHVI_E_ABI_MISMATCH;
    if (g_present.load()) return SHVI_E_INVALID_ARG;  // une seule fois : un autre fil peut deja s'en servir
    g_host = *host;
    g_present.store(true);
    return SHVI_OK;
}

bool Present() { return g_present.load(); }
bool Fenetre() { return g_present.load() && g_host.version >= kFenetre; }

void Panel(const char* utf8) {
    if (!g_present.load()) return;
    const std::size_t n = utf8 ? std::strlen(utf8) : 0;
    g_host.panel(n ? utf8 : "", static_cast<std::uint32_t>(n), g_host.user);
}

void Order(const char* utf8, std::uint32_t length) {
    if (!Fenetre() || !utf8 || !length || length >= kOrdre) return;
    std::lock_guard<std::mutex> l(g_verrou);
    // Le jeu en pause ne lit rien : on garde les derniers.
    if (g_ordres.size() >= kOrdres) g_ordres.pop_front();
    g_ordres.emplace_back(utf8, length);
}

std::int32_t NextOrder(char* out, std::int32_t size) {
    if (!out || size <= 0) return 0;
    out[0] = 0;
    std::lock_guard<std::mutex> l(g_verrou);
    if (g_ordres.empty()) return 0;
    const std::string o = std::move(g_ordres.front());
    g_ordres.pop_front();
    const std::size_t n = std::min(o.size(), static_cast<std::size_t>(size) - 1);
    std::memcpy(out, o.data(), n);
    out[n] = 0;
    return static_cast<std::int32_t>(n);
}

}  // namespace shvi::hnh
