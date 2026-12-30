# Copie modifiee de `netwatch` 0.20.3 (n0 team, MIT OR Apache-2.0)

HNH, 29 decembre 2026. La bibliotheque d'origine lit les interfaces du PC en ouvrant une partie, puis a chaque changement de reseau : une question
ARP a la box, qui sort donc du PC, et une question WMI sans limite de temps, dont une partie sur le fil unique du reseau. Tant que tout reste sur
127.0.0.1, rien de cela ne sert : Windows prend ici le chemin que la bibliotheque prevoit pour les systemes sans liste d'interfaces
(`posix_minimal`, `noop`).

Change : `build.rs`, `Cargo.toml`, `src/interfaces.rs`, `src/netmon.rs`, `src/netmon/actor.rs` ; `windows.rs` retires. Le reste est l'original.
Ajoute le 30 decembre : `src/garde.rs`, appele par `src/udp.rs`. Une prise que HNH ouvre ne parle qu'a qui lui a parle, ou a qui HNH a choisi
d'appeler (`appeler`) : un visiteur ne peut plus faire envoyer de paquets par ce PC a une adresse de son choix.
**Avant d'ouvrir internet**, il faudra de nouveau connaitre les adresses de ce PC : par `netdev` sans son option `gateway` (pas d'ARP), dans
`spawn_blocking`, et sans WMI.

# Netwatch

`netwatch` is a cross-platform library for monitoring of networking interfaces
and route changes.

Used in [iroh](https://github.com/n0-computer/iroh), created with love by the
[n0 team](https://n0.computer/).

# License

This project is licensed under either of

 * Apache License, Version 2.0, ([LICENSE-APACHE](LICENSE-APACHE) or
   http://www.apache.org/licenses/LICENSE-2.0)
 * MIT license ([LICENSE-MIT](LICENSE-MIT) or
   http://opensource.org/licenses/MIT)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this project by you, as defined in the Apache-2.0 license,
shall be dual licensed as above, without any additional terms or conditions.
