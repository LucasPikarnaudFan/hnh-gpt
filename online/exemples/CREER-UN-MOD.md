# Créer un mod HNH

Un mod est un dossier avec deux fichiers de texte. Pas de programme, rien à compiler.

- `mod.json` : sa carte d'identité (voir plus bas).
- `contenu.json` : ce qu'il fait. 32 Ko au plus. Une clé inconnue est refusée, avec sa ligne.

## Le plus petit mod

Il ne change que la taille des marqueurs, chez toi :

```json
{ "api": "1.0.0", "id": "moi.gros-marqueurs", "local": { "tailles": { "marqueur": 2 } } }
```

Son `mod.json` :

```
{
  "id": "moi.gros-marqueurs",
  "nom": "Gros marqueurs",
  "auteur": "Moi",
  "version": "1.0.0",
  "api_mods": "1.0.0",
  "role": "personnel",
  "genre": "declaratif",
  "licence": "CC0-1.0",
  "parametres": {},
  "sauvegarde": 0
}
```

- `id` s'écrit `auteur.nom` (minuscules sans accent, chiffres, `-`, `_`), le même dans les deux fichiers.
- `genre` vaut `declaratif` ; `role` vaut `personnel` ou `commun` (voir plus bas) ; `sauvegarde` vaut 1 s'il y a un défi, 0 sinon.
- `fichiers` (la liste des fichiers, leur taille et leur empreinte) n'est jamais écrit à la main : HNH le fait (`sceller`), et on le refait après chaque changement.
- `parametres` : les réglages proposés au joueur (type, bornes, `defaut`) ; `{}` s'il n'y en a pas.
- Facultatif : `description`, `provenance`, `redistribuable`.

## Ce qu'on peut écrire

`local` (chez soi, les autres n'installent rien ; `mod.json` : `"personnel"`)

| Clé | Contenu |
|---|---|
| `palette` | `marqueur`, `marqueur_suivant`, `texte`, `contour` en `"#RRGGBB"` |
| `tailles` | `marqueur`, `texte` : de 0.5 à 3 |
| `textes` | `titre`, `description` |

`defi` (à plusieurs, le même chez tous ; `mod.json` : `"commun"`)

| Clé | Contenu |
|---|---|
| `titre`, `reussite` | le nom du défi et le message de fin |
| `points` | 1 à 32, passés dans l'ordre : `texte`, `x`, `y`, `z`, `rayon` (1 à 50) |
| `roles` | facultatif : `siege` (`conducteur`, `passager` ou `libre`), `min`, `max` |
| `marqueurs` | facultatif, 32 au plus : `texte`, `x`, `y`, `z` |
| `recompense` | facultatif : `argent`, 10000 au plus, payée une seule fois par campagne |
| `livree` | facultatif : `couleur`, `couleur2`, et `repli` (couleur unie si la livrée ne peut pas se montrer) |

C'est l'hôte qui juge qu'un point est passé, avec ce que son jeu voit : écrire le mod ne permet pas de tricher.

## À vérifier

Les positions de l'exemple « Convoi » sont inventées (x = 100, 250, 400 ; y = 0 ; z = 10) : elles sont à relever en jeu avant d'y jouer.
