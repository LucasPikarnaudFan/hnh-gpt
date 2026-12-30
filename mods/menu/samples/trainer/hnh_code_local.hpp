// SPDX-License-Identifier: GPL-3.0-or-later
// Passage local du code du seul hote au launcher. Aucune sortie dans les journaux.
#pragma once
#include <cstdint>
#include <cstdio>
#include <cwchar>
#include <string>
#include <string_view>

#if defined(_WIN32)
extern "C" {
__declspec(dllimport) unsigned long __stdcall GetEnvironmentVariableW(const wchar_t*, wchar_t*, unsigned long);
__declspec(dllimport) unsigned long __stdcall GetFileAttributesW(const wchar_t*);
__declspec(dllimport) int __stdcall MoveFileExW(const wchar_t*, const wchar_t*, unsigned long);
}
#endif

namespace hnh_online {
class CodeLocal final {
    std::wstring chemin_;
    std::string dernier_;
    std::uint32_t controle_ = 0;
    bool publie_ = false, lecture_ = false;
#if defined(_WIN32)
    static std::wstring Variable(const wchar_t* nom) {
        const auto n = GetEnvironmentVariableW(nom, nullptr, 0);
        if (!n || n > 32767) return {};
        std::wstring resultat(n, 0);
        auto m = GetEnvironmentVariableW(nom, resultat.data(), n);
        if (!m || m >= n) return {};
        resultat.resize(m);
        return resultat;
    }
    static bool DossierOrdinaire(const std::wstring& repertoire) {
        if (repertoire.size()<4 || repertoire[1]!=L':' || repertoire[2]!=L'\\' ||
            !((repertoire[0]>=L'A' && repertoire[0]<=L'Z') || (repertoire[0]>=L'a' && repertoire[0]<=L'z')) ||
            repertoire.find_first_of(L":/",2)!=std::wstring::npos) return false;
        for (auto k=repertoire.size(); k>2; k=repertoire.rfind(L'\\',k-1)) {
            const auto morceau=repertoire.substr(0,k);
            if (morceau.back()==L'.' || morceau.back()==L' ' || morceau.back()==L'\\') return false;
            const auto a=GetFileAttributesW(morceau.c_str());
            if (a==0xFFFFFFFFUL || !(a&16UL) || (a&0x400UL)) return false;
        }
        return true;
    }
    bool Ecrire(const std::string& code) {
        const auto dir = chemin_.substr(0,chemin_.rfind(L'\\'));
        if (!DossierOrdinaire(dir)) return false;
        const auto attr = GetFileAttributesW(chemin_.c_str());
        if (attr!=0xFFFFFFFFUL && (!publie_ || (attr & (16UL|0x400UL)))) return false;
        // Creation exclusive, sur le meme volume. On ne touche jamais au fichier temporaire d'un autre.
        const std::wstring tmp=chemin_+L".tmp";
        std::FILE* f=nullptr;
        if (_wfopen_s(&f,tmp.c_str(),L"wbx")!=0 || !f) return false;
        const bool plein = std::fwrite(code.data(),1,code.size(),f)==code.size();
        const bool ferme = std::fclose(f)==0;
        if (plein && ferme && MoveFileExW(tmp.c_str(),chemin_.c_str(),publie_ ? 1UL : 0UL)) return true;
        _wremove(tmp.c_str());
        return false;
    }
#endif
public:
    CodeLocal() = default;
    CodeLocal(const CodeLocal&)=delete;
    CodeLocal& operator=(const CodeLocal&)=delete;
    ~CodeLocal() { Effacer(); }
    void Ouvrir() {
        Effacer();
        chemin_.clear();
        lecture_ = false;
#if defined(_WIN32)
        const std::wstring fichier=Variable(L"HNH_CODE_FICHIER");
        if (fichier.empty()) return;
        const std::wstring local=Variable(L"LOCALAPPDATA");
        const auto dossier=local+L"\\HNH Online codes";
        if (local.empty() || fichier.size()!=dossier.size()+37 || fichier[dossier.size()]!=L'\\' ||
            _wcsnicmp(fichier.c_str(), dossier.c_str(), dossier.size())!=0 || fichier.substr(fichier.size()-4)!=L".txt") return;
        for (std::size_t k=dossier.size()+1; k<fichier.size()-4; ++k)
            if (!std::wcschr(L"0123456789abcdefABCDEF",fichier[k])) return;
        if (DossierOrdinaire(dossier) && GetFileAttributesW(fichier.c_str())==0xFFFFFFFFUL) chemin_=fichier;
#endif
    }
    void Effacer() {
#if defined(_WIN32)
        if (!publie_) return;
        if (chemin_.empty() || !DossierOrdinaire(chemin_.substr(0,chemin_.rfind(L'\\')))) return;
        const auto a=GetFileAttributesW(chemin_.c_str());
        if (a!=0xFFFFFFFFUL && ((a&(16UL|0x400UL)) || _wremove(chemin_.c_str())!=0)) return;
        publie_=false;
        dernier_.clear();
#endif
    }
    template<class Lire>
    void Suivre(bool hote, std::uint32_t t, Lire&& lire) {
#if defined(_WIN32)
        if (chemin_.empty()) return;
        if (!hote) {
            if (lecture_ || (publie_ && t-controle_>=250)) { controle_=t; Effacer(); }
            lecture_=false;
            return;
        }
        if (lecture_ && t-controle_<250) return;
        lecture_=true;
        controle_=t;
        std::string code=lire();
        if (code==dernier_) return;
        if (code.size()<=5 || code.size()>=512 || code.compare(0,4,"HNH1")!=0 ||
            code.find_first_not_of("0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-",4)!=std::string::npos) {
            Effacer();
            return;
        }
        if (!Ecrire(code)) { Effacer(); return; }
        publie_=true;
        dernier_=std::move(code);
#else
        (void)hote; (void)t; (void)lire;
#endif
    }
};
}  // namespace hnh_online
