// SPDX-License-Identifier: GPL-3.0-or-later
//! Le relais imité, en programme à part, pour les essais du launcher (`tests/TestClub1160.cs`) : il dit son adresse, sur ce PC seulement, et
//! s'arrête quand son entrée se ferme.
#[path = "../../essais/relais_d_essai.rs"]
mod relais;

fn main() {
    let r = relais::Relais::ouvrir(0);
    println!("{}", r.adresse);
    let _ = std::io::stdin().read_line(&mut String::new());
}
