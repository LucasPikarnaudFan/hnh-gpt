        // La premiere page (hnh_textes.hpp). Les favoris, la ligne trouvee, les dernieres utilisees et les touches s'y ajoutent dans hnh_aides.hpp.
        {"favoris", "favoris", "Favoris", "Favourites", "Cherche une ligne, garde tes préférées, donne-leur une touche.", "Find a line, keep the ones you like, give them a key.", {
            {"Chercher", "Search", false, {
                F("menu.cherche", "Chercher dans le menu", "Search the menu", "Ouvre la liste, tape quelques lettres, puis Entrée. La ligne trouvée se met juste en dessous.",
                  "Open the list, type a few letters, then Enter. The line it finds goes just below."),
                F("menu.touche", "Touche pour cette ligne", "Key for this line", "Fenêtre fermée, cette touche fait la même chose qu'un clic sur la ligne trouvée.",
                  "With the window closed, this key does the same as a click on the line found."),
            }},
            {"Tout de suite", "Right away", false, {
                F("veh.appeler", "Appeler mon dernier véhicule", "Call my last vehicle", "Il vient devant toi, où qu'il soit. S'il n'existe plus, un pareil apparaît.",
                  "It comes in front of you, wherever it is. If it is gone, one just like it appears.")
                    .Verbe("Appeler", "Call"),
                F("menu.preferee", "Mon véhicule préféré", "My favourite vehicle", "Monte dans un véhicule et garde-le : tu peux le faire apparaître devant toi quand tu veux.",
                  "Get in a vehicle and keep it: you can then spawn it in front of you whenever you want.")
                    .Avec("veh.preferee", "Faire venir", "Bring it").Avec("veh.garderpreferee", "Garder celui-ci", "Keep this one"),
                F("veh.neuf", "Véhicule comme neuf", "Vehicle good as new", "Réparé, lavé et remis sur ses roues d'un seul coup. Marche aussi à pied, juste à côté.",
                  "Repaired, washed and back on its wheels in one go. Also works on foot, right next to it.")
                    .Verbe("Remettre à neuf", "Make it new"),
                F("tp.retour", "Revenir où j'étais", "Back to where I was", "Te ramène là où tu étais avant ta dernière téléportation. Encore une fois : l'autre sens.",
                  "Takes you back to where you were before your last teleport. Once more: the other way.")
                    .Verbe("Revenir", "Go back"),
            }},
            {"Raccourcis clavier", "Keyboard shortcuts", false, {
                F("menu.conseilles", "Raccourcis conseillés", "Suggested shortcuts", "F2 soigner, F3 véhicule comme neuf, Inser l'appeler, Suppr revenir, Début véhicule préféré, Fin point GPS.",
                  "F2 heal, F3 vehicle good as new, Insert call it, Delete go back, Home favourite vehicle, End GPS point.")
                    .Verbe("Mettre", "Set"),
            }},
        }},
