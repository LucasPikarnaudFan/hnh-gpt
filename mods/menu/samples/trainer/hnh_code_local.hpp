// SPDX-License-Identifier: GPL-3.0-or-later
// Passage local du code du seul hote au launcher. Aucune sortie dans les journaux.
#pragma once
#include <cstdint>
#include <cstdio>
#include <cwchar>
#include <string>
#include <string_view>
#include <vector>
#include <algorithm>
#include "hnh_online_lignes.hpp"

#if defined(_WIN32)
extern "C" {
__declspec(dllimport) unsigned long __stdcall GetEnvironmentVariableW(const wchar_t*, wchar_t*, unsigned long);
__declspec(dllimport) unsigned long __stdcall GetFileAttributesW(const wchar_t*);
__declspec(dllimport) int __stdcall MoveFileExW(const wchar_t*, const wchar_t*, unsigned long);
}
#endif

namespace hnh_online {
class CodeLocal final {
    struct Ami {std::string id, nom;};
    std::vector<Ami> amis_;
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
    static bool EcrireFichier(const std::wstring& chemin,const std::string& code,bool remplace) {
        const auto dir = chemin.substr(0,chemin.rfind(L'\\'));
        if (!DossierOrdinaire(dir)) return false;
        const auto attr = GetFileAttributesW(chemin.c_str());
        if (attr!=0xFFFFFFFFUL && (!remplace || (attr & (16UL|0x400UL)))) return false;
        // Creation exclusive, sur le meme volume. On ne touche jamais au fichier temporaire d'un autre.
        const std::wstring tmp=chemin+L".tmp";
        std::FILE* f=nullptr;
        if (_wfopen_s(&f,tmp.c_str(),L"wbx")!=0 || !f) return false;
        const bool plein = std::fwrite(code.data(),1,code.size(),f)==code.size();
        const bool ferme = std::fclose(f)==0;
        if (plein && ferme && MoveFileExW(tmp.c_str(),chemin.c_str(),remplace ? 1UL : 0UL)) return true;
        _wremove(tmp.c_str());
        return false;
    }
#endif
public:
    CodeLocal() = default;
    CodeLocal(const CodeLocal&)=delete;
    CodeLocal& operator=(const CodeLocal&)=delete;
    ~CodeLocal() { Effacer(); }
    static std::string LirePetit(const std::wstring& fichier,std::size_t limite) {
#if defined(_WIN32)
        if (!DossierOrdinaire(fichier.substr(0,fichier.rfind(L'\\')))) return {};
        const auto a=GetFileAttributesW(fichier.c_str());
        if (a==0xFFFFFFFFUL || a&(16UL|0x400UL)) return {};
        std::FILE* f=nullptr;
        if (_wfopen_s(&f,fichier.c_str(),L"rb") || !f) return {};
        std::string texte(limite+1,'\0');
        const auto n=std::fread(texte.data(),1,texte.size(),f);
        const bool ok=!std::ferror(f);
        std::fclose(f);
        if (!ok || n>limite) return {};
        texte.resize(n);
        return texte;
#else
        (void)fichier; (void)limite; return {};
#endif
    }
    static std::wstring Profil() {
#if defined(_WIN32)
        const auto fichier=Variable(L"HNH_CREATEUR_FICHIER"), local=Variable(L"LOCALAPPDATA");
        const auto dir=local+L"\\HNH Online codes";
        if (local.empty() || fichier.size()!=dir.size()+39 || _wcsnicmp(fichier.c_str(),dir.c_str(),dir.size())!=0 ||
            fichier[dir.size()]!=L'\\' || fichier.substr(fichier.size()-6)!=L".perso" || !DossierOrdinaire(dir)) return {};
        for (auto k=dir.size()+1; k<dir.size()+33; ++k)
            if (!std::wcschr(L"0123456789abcdefABCDEF",fichier[k])) return {};
        const auto a=GetFileAttributesW(fichier.c_str());
        if (a!=0xFFFFFFFFUL && (a&(16UL|0x400UL))) return {};
        return fichier;
#else
        return {};
#endif
    }
    static bool Garder(const std::wstring& fichier,const std::string& style) {
#if defined(_WIN32)
        return !fichier.empty() && fichier==Profil() && !style.empty() && style.size()<=1024 && EcrireFichier(fichier,style,true);
#else
        (void)fichier; (void)style; return false;
#endif
    }
    void AmisDuLauncher() {
        amis_.clear();
        if (chemin_.empty()) return;
        const std::string t=LirePetit(chemin_+L".amis",16384);
        std::size_t i=0;
        while (i<t.size() && amis_.size()<64) {
            const auto nl=t.find('\n',i);
            std::string ligne=t.substr(i,nl-i);
            i=nl==std::string::npos ? t.size() : nl+1;
            if (!ligne.empty() && ligne.back()=='\r') ligne.pop_back();
            if (ligne.size()<66 || ligne.size()>210 || ligne[64]!='\t') continue;
            const auto id=ligne.substr(0,64), nom=ligne.substr(65);
            if (id.find_first_not_of("0123456789abcdefABCDEF")!=std::string::npos || nom.find_first_not_of(" ")==std::string::npos ||
                nom!=lignes::Montrable(nom,36) || nom.find('|')!=std::string::npos ||
                std::any_of(amis_.begin(),amis_.end(),[&](const auto& a){return a.id==id;})) continue;
            amis_.push_back({id,nom});
        }
    }
    bool Possible() const { return publie_ && !chemin_.empty(); }
    const auto& Amis() const { return amis_; }
    bool Inviter(const std::string& ami) {
#if defined(_WIN32)
        if (!Possible() || (ami!="ami" && std::none_of(amis_.begin(),amis_.end(),[&](const auto& a){return a.id==ami;}))) return false;
        return EcrireFichier(chemin_+L".inviter",ami,false);
#else
        (void)ami; return false;
#endif
    }
    void Ouvrir() {
        Effacer();
        chemin_.clear();
        amis_.clear();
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
        const auto req=chemin_+L".inviter";
        const auto b=GetFileAttributesW(req.c_str());
        if (b!=0xFFFFFFFFUL && !(b&(16UL|0x400UL))) _wremove(req.c_str());
        amis_.clear();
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
        if (!EcrireFichier(chemin_,code,publie_)) { Effacer(); return; }
        AmisDuLauncher();
        publie_=true;
        dernier_=std::move(code);
#else
        (void)hote; (void)t; (void)lire;
#endif
    }
};
}  // namespace hnh_online
