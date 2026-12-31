#pragma once
// Le créateur du salon ne reçoit ni un identifiant de modèle ni un nom d'action.
// Seuls des éléments locaux proposés pour le personnage joué sont essayables.
namespace trainer::hnh {

class CatalogueSession {
public:
    using Ligne = std::vector<std::pair<std::uint32_t,std::string>>;
    static constexpr int kChamps=22;
    static const std::vector<std::uint32_t>& Parties(int champ) {
        static const auto familles=[] {
            std::array<std::vector<std::uint32_t>,kChamps> r;
            const auto liste=[&](int i, std::initializer_list<const char*> mots) {
                for (auto mot:mots) r[static_cast<std::size_t>(i)].push_back(HashName32(mot));
            };
            liste(2,{"hair"});
            liste(4,{"necklace","necklaces","neckwear","chain"});
            liste(7,{"glasses","eyewear"});
            // Les équipements de mission, protections et étuis restent intacts.
            liste(9,{"shirt","shirts","top","tops","tshirts","tanktops","sweatshirts","hoodie","hoodies",
                     "jacket","jackets","outerwear","coat","coats"});
            liste(10,{"pants","trousers","bottoms","shorts","skirt","skirts"});
            liste(11,{"shoes","boots","footwear"});
            liste(12,{"haircolor"});
            liste(13,{"hat","hats","headwear"});
            liste(14,{"watch","watches"});
            liste(15,{"bracelet","bracelets"});
            liste(16,{"ring","rings"});
            liste(17,{"earring","earrings"});
            liste(18,{"gloves"});
            liste(19,{"scarf","tie"});
            liste(20,{"belt","belts"});
            liste(21,{"socks"});
            return r;
        }();
        return familles[static_cast<std::size_t>(champ>0 && champ<kChamps ? champ : 0)];
    }
    void Oublier() { lus_.fill(false); prochaine_=1; }
    // Étaler le premier affichage sur plusieurs images sans appeler de
    // fonction de pose. Inactif dès que toutes les familles ont été lues.
    void Preparer(const Look& look, const Ref& ped, std::uint32_t qui) {
        if (qui!=kJason && qui!=kLucia) return;
        if (look.Revision()!=revision_ || en_!=anglais || !Same(ped,ped_) || qui_!=qui) Oublier();
        while (prochaine_<kChamps && (Parties(prochaine_).empty() || lus_[static_cast<std::size_t>(prochaine_)])) ++prochaine_;
        if (prochaine_<kChamps) Lire(look,ped,qui,prochaine_);
    }
    // Cette famille est-elle déjà lue, pour ce personnage et cet état de la base ?
    bool Prete(const Look& look, const Ref& ped, std::uint32_t qui, int champ) const {
        return champ>0 && champ<kChamps && look.Revision()==revision_ && en_==anglais && Same(ped,ped_) && qui_==qui && lus_[static_cast<std::size_t>(champ)];
    }
    // Une ligne par famille et par instantané. Le menu la réemploie d'une
    // image à la suivante sans nouvelle lecture de la base ni des étiquettes.
    const Ligne& Lire(const Look& look, const Ref& ped, std::uint32_t qui, int champ) {
        const auto& parties=Parties(champ);
        if (parties.empty() || !look.Lu(ped) || (qui!=kJason && qui!=kLucia)) return vide_;
        if (look.Revision()!=revision_ || en_!=anglais || !Same(ped,ped_) || qui_!=qui) {
            Oublier();
            revision_=look.Revision();
            en_=anglais;
            ped_=ped;
            qui_=qui;
        }
        const auto k=static_cast<std::size_t>(champ);
        auto& ligne=lignes_[k];
        if (lus_[k]) return ligne;
        ligne.clear();
        std::vector<std::pair<std::uint32_t,std::string>> pieces;
        for (auto part:parties) {
            auto compatibles=look.QuiLuiVont(part);
            if (compatibles.empty()) continue;
            const auto nom=look.NomDeLaPartie(part);
            for (const auto& i:compatibles) {
                if (!i.item || i.part!=part) continue;
                auto texte=look.NomClair(i);
                if (texte.empty()) texte=nom;
                else if (parties.size()>1 && texte!=nom) texte=nom+" · "+texte;
                pieces.emplace_back(i.item,std::move(texte));
            }
        }
        lus_[k]=true;
        if (pieces.empty()) return ligne;
        std::sort(pieces.begin(),pieces.end(),[](const auto& a, const auto& b) {
            return a.second!=b.second ? a.second<b.second : a.first<b.first;
        });
        if (pieces.size()>Look::kDansUnePartie) pieces.resize(Look::kDansUnePartie);
        std::vector<std::string> textes;
        textes.reserve(pieces.size());
        for (auto& i:pieces) textes.push_back(std::move(i.second));
        auto etiquettes=Look::Numeroter(textes);
        ligne.reserve(pieces.size()+1);
        ligne.emplace_back(0u,Dit("Origine","Original"));
        for (std::size_t i=0;i<pieces.size();++i)
            ligne.emplace_back(pieces[i].first,std::move(etiquettes[i]));
        return ligne;
    }
    bool Ajouter(const Look& look, const Ref& ped, std::uint32_t qui, int champ, std::uint32_t code,
                 std::vector<Look::Swap>& lot) {
        const auto& parties=Parties(champ);
        const auto* i=look.Trouver(code);
        if (!code || !i || std::find(parties.begin(),parties.end(),i->part)==parties.end()) return false;
        const auto& liste=Lire(look,ped,qui,champ);
        if (std::none_of(liste.begin(),liste.end(),[&](const auto& p){return p.first==code;}) ||
            !look.Convient(*i) || !Look::Connu(code)) return false;
        // Remplacement atomique de la même famille. Une pièce orpheline
        // empêcherait le retour à l'origine, la laisser en place.
        for (const auto& p:look.LesPieces()) {
            if (std::find(parties.begin(),parties.end(),p.part)==parties.end()) continue;
            if (p.item==code || !Look::Connu(p.item)) return false;
        }
        for (const auto& p:look.LesPieces())
            if (std::find(parties.begin(),parties.end(),p.part)!=parties.end())
                lot.push_back({p.part,p.item,0,0,champ});
        lot.push_back({i->part,0,code,look.EtatDe(code),champ});
        return true;
    }
private:
    Ref ped_{};
    int prochaine_=1;
    std::uint64_t revision_=0;
    std::uint32_t qui_=0;
    bool en_=false;
    std::array<bool,kChamps> lus_{};
    std::array<Ligne,kChamps> lignes_{};
    Ligne vide_;
};
}  // namespace trainer::hnh
