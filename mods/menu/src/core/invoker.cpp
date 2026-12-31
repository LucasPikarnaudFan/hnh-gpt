#include "invoker.h"

#include "log.h"

#include <windows.h>

#include <malloc.h>

namespace shvi {
namespace {

// HNH : lit la faute au moment ou elle arrive, avant que la pile soit deroulee.
int LireFaute(const EXCEPTION_POINTERS* p, Faute* f) {
    const EXCEPTION_RECORD* r = p->ExceptionRecord;
    f->code = r->ExceptionCode;
    f->ou = reinterpret_cast<std::uintptr_t>(r->ExceptionAddress);
    f->adresse = r->NumberParameters >= 2 ? static_cast<std::uintptr_t>(r->ExceptionInformation[1]) : 0;
    return EXCEPTION_EXECUTE_HANDLER;
}

// No C++ objects in here: __try can't coexist with unwinding in one frame.
bool CallTargetSeh(const NativeTarget* t, rage::NativeCallContext* ctx, rage::VectorFixupFn fix, Faute* faute) {
    __try {
        if (t->handler) {
            t->handler(ctx);
            fix(ctx);
        } else {
            t->thunk(t->fn, ctx);  // writes script-layout results itself
        }
        return true;
    } __except (LireFaute(GetExceptionInformation(), faute)) {
        return false;
    }
}

}  // namespace

NativeTarget Invoker::Lookup(std::uint64_t hash) {
    if (auto it = cache_.find(hash); it != cache_.end()) return it->second;
    NativeTarget h = resolver_ ? resolver_(hash) : NativeTarget{};
    cache_.emplace(hash, h);  // negative results are cached too
    if (!h.Valid()) SHVI_LOG("invoker: native 0x%016llX is not registered in this build", hash);
    return h;
}

void Invoker::Begin(std::uint64_t hash) {
    requestedHash_ = hash;
    hash_ = crossmap_ ? crossmap_->Map(hash) : hash;
    ctx_ = {};
    ctx_.ret = ret_;
    ctx_.args = args_;
    std::memset(ret_, 0, sizeof(ret_));
    std::memset(args_, 0, sizeof(args_));  // engine thunks read missing args as 0
}

void Invoker::Push64(std::uint64_t v) {
    if (ctx_.argCount < kMaxArgs) args_[ctx_.argCount++] = v;
}

std::uint64_t* Invoker::CallImpl(bool gated) {
    lastFailed_ = true;
    if (gated && gate_ && !gate_()) return ret_;
    if (gated && denylist_ && (denylist_->Contains(hash_) || denylist_->Contains(requestedHash_))) {
        ++denied_;
        return ret_;
    }
    if (gated && !stopped_.empty() && stopped_.count(hash_)) {  // HNH : elle a deja fait une faute
        ++denied_;
        return ret_;
    }
    if (gated && guard_.retient && guard_.retient(hash_)) {  // HNH 1.16.1 : le script du moment ne possede rien (hnh_passage.h)
        ++denied_;
        return ret_;
    }
    NativeTarget t = Lookup(hash_);
    if (!t.Valid()) {
        ++unresolved_;
        return ret_;
    }
    const std::uint64_t hash = hash_;  // la fonction du jeu peut rappeler un script, qui rappellerait ici
    alignas(16) std::uint64_t mots[CallGuard::kMots];
    if (guard_.note) guard_.note(mots);
    Faute faute;
    if (!CallTargetSeh(&t, &ctx_, fixup_, &faute)) {
        if (faute.code == EXCEPTION_STACK_OVERFLOW) _resetstkoflw();  // sinon la prochaine ferme le jeu
        remis_ = guard_.remet ? guard_.remet(mots) : 0;
        ++faults_;
        g_fautes.fetch_add(1, std::memory_order_relaxed);
        stopped_.insert(hash);
        std::memset(ret_, 0, sizeof(ret_));
        lastFailed_ = true;
        // une seule ligne par fonction : elle n'est plus appelee
        SHVI_LOG("invoker: native 0x%016llX faulted: code %08X at %p on address %p; script lock released %u time(s), context %05X%s; "
                 "not called again until the game closes",
                 hash, faute.code, reinterpret_cast<void*>(faute.ou), reinterpret_cast<void*>(faute.adresse), remis_ & 0xFFFFu, remis_ >> 16,
                 guard_.remet ? "" : " (no guard)");
        return ret_;
    }
    lastFailed_ = false;
    return ret_;
}

}  // namespace shvi
