// HNH Launcher : les mises à jour d'un PC à l'autre par le réseau de la maison (et, si on le
// permet, par Radmin VPN pour un PC d'une autre maison), sans dossier partagé ni disque
// externe. Le PC dont l'installation est à jour « partage » tant que son launcher est ouvert ;
// un autre PC le choisit comme source et y prend ses mises à jour, comme dans un dossier. Le
// protocole est décrit dans FORMAT.md (version 2).
//
//  - On regarde par quelle carte réseau arrive chaque connexion. Par une carte de la maison :
//    seules les adresses privées sont servies. Par la carte de Radmin VPN : seulement si le
//    partage par Radmin VPN est permis sur ce PC, et seulement les adresses de ce réseau Radmin.
//    Par n'importe quel autre VPN : rien. Le client ne demande qu'à ces mêmes adresses.
//  - Un code de 10 caractères, affiché sur le PC qui partage, protège tout. Chaque connexion
//    tire une clé Diffie-Hellman (P-256) jetée après usage ; la clé de la connexion vient de
//    cette clé et du code (PBKDF2). Chaque demande est signée (HMAC-SHA256), chaque réponse
//    aussi (le PC qui répond prouve qu'il connaît le code), tout ce qui passe est chiffré
//    (AES-256). Le code ne passe jamais sur le réseau, et un enregistrement de ce qui y passe
//    ne permet ni de le deviner ni de rien déchiffrer, même avec le code.
//  - Le PC qui partage ne sert que les fichiers de sa liste, celle que « Préparer une source »
//    mettrait dans un dossier : ni réglages, ni journaux, ni sauvegardes, ni rien d'autre.
//  - Pendant que le jeu tourne sur le PC qui partage, aucun fichier n'est envoyé.
//  - Le jeu (jeu\**) va du PC qui partage aux autres PC (HNH-Setup, « Depuis le PC qui
//    partage ») par ce partage seulement (règle 22, 12 déc. 2026 vers 19h35) : à la maison, par une
//    carte de la maison, entre adresses privées du même réseau ; à distance, par Radmin VPN si le
//    partage y est permis. Jamais par un autre VPN, Internet, GitHub ni un serveur : il n'est
//    alors ni listé ni servi, et un PC ne le demande qu'à une adresse de ces deux réseaux.
//  - Sans code, une seule chose, et pour la maison seulement : une page pour le navigateur, qui
//    donne le launcher lui-même (pour qu'un PC neuf l'ait la première fois). Par Radmin VPN,
//    rien sans le code : ni page, ni fichier, ni le nom de ce PC.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net;
using System.Net.NetworkInformation;
using System.Net.Sockets;
using System.Numerics;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Threading.Tasks;

namespace Hnh
{
    // « hnh://NOM-DU-PC:51573 » : une source réseau, telle que les réglages la gardent.
    static class AdresseReseau
    {
        public const string Prefixe = "hnh://";
        public const int PortParDefaut = 51573;

        public static bool Est(string s) { return s != null && s.Trim().StartsWith(Prefixe, StringComparison.OrdinalIgnoreCase); }

        public static string Ecrire(string hote, int port)
        {
            return Prefixe + (hote.Contains(":") ? "[" + hote + "]" : hote) + ":" + port.ToString(CultureInfo.InvariantCulture);
        }

        public static bool Lire(string s, out string hote, out int port)
        {
            hote = "";
            port = PortParDefaut;
            if (!Est(s)) return false;
            string r = s.Trim().Substring(Prefixe.Length).TrimEnd('/');
            string p = null;
            if (r.StartsWith("[", StringComparison.Ordinal))
            {
                int f = r.IndexOf(']');
                if (f < 0) return false;
                hote = r.Substring(1, f - 1);
                string reste = r.Substring(f + 1);
                if (reste.Length > 0)
                {
                    if (!reste.StartsWith(":", StringComparison.Ordinal)) return false;
                    p = reste.Substring(1);
                }
            }
            else
            {
                int d = r.LastIndexOf(':');
                if (d >= 0) { hote = r.Substring(0, d); p = r.Substring(d + 1); }
                else hote = r;
            }
            if (p != null && (!int.TryParse(p, NumberStyles.None, CultureInfo.InvariantCulture, out port) || port < 1 || port > 65535)) return false;
            return HoteValide(hote);
        }

        // Un nom de PC ou une adresse IP.
        public static bool HoteValide(string h)
        {
            if (string.IsNullOrEmpty(h) || h.Length > 253) return false;
            foreach (char c in h)
                if (!((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '-' || c == '.' || c == ':' || c == '%' || c == '_')) return false;
            return true;
        }

        // Ce qu'on tape (« PC-SALON », « 192.168.1.20 », « 192.168.1.20:51573 », « hnh://PC-SALON »)
        // en adresse propre ; null si ce n'est pas lisible.
        public static string DepuisSaisie(string s)
        {
            if (string.IsNullOrWhiteSpace(s)) return null;
            string t = s.Trim().TrimStart('\\').TrimEnd('\\', '/');
            string hote;
            int port;
            IPAddress ip;
            if (Est(t)) return Lire(t, out hote, out port) ? Ecrire(hote, port) : null;
            if (IPAddress.TryParse(t, out ip) && t.IndexOf(':') < 0 || (ip != null && ip.AddressFamily == AddressFamily.InterNetworkV6 && !t.StartsWith("[", StringComparison.Ordinal)))
                return Ecrire(t, PortParDefaut);
            return Lire(Prefixe + t, out hote, out port) ? Ecrire(hote, port) : null;
        }

        // Le nom à montrer : « PC-SALON » (port gardé s'il n'est pas celui d'origine).
        public static string Nom(string adresse)
        {
            string h;
            int p;
            if (!Lire(adresse, out h, out p)) return adresse ?? "";
            return p == PortParDefaut ? h : h + " (port " + p + ")";
        }
    }

    // Une source d'installation d'après son adresse : un dossier, ou un PC du réseau de la maison.
    static class Sources
    {
        public static string Propre(string adresse)
        {
            if (string.IsNullOrWhiteSpace(adresse)) return "";
            if (AdresseReseau.Est(adresse))
            {
                string h;
                int p;
                return AdresseReseau.Lire(adresse, out h, out p) ? AdresseReseau.Ecrire(h, p) : adresse.Trim();
            }
            return Chemins.Propre(adresse);
        }

        public static bool Memes(string a, string b)
        {
            return string.Equals(Propre(a), Propre(b), StringComparison.OrdinalIgnoreCase);
        }

        public static ISourceFichiers Ouvrir(string adresse, ReglagesAppli r)
        {
            if (string.IsNullOrWhiteSpace(adresse)) return null;
            // (1.5.3, décision I : rien sur un autre PC ; EntrePc.)
            if (!EntrePc.Permis && EntrePc.DUnAutrePc(adresse)) return null;
            if (!AdresseReseau.Est(adresse)) return new SourceDossier(adresse);
            string hote;
            int port;
            AdresseReseau.Lire(adresse, out hote, out port);
            return new SourceReseau(hote, port, r != null ? CodePartage.Lire(r.CodeReseau) : "", r != null ? r.SourceReseauIp : "");
        }
    }

    // Le code du partage : 10 caractères tirés au hasard parmi 32 (50 bits), sans 0, 1, I ni O.
    static class CodePartage
    {
        public const string Alphabet = "23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
        public const int Longueur = 10;
        public const int Iterations = 100000;
        static readonly byte[] Entropie = Encoding.ASCII.GetBytes("HNH-Launcher/partage/1");

        public static string Nouveau()
        {
            byte[] o = Protocole.Octets(Longueur);
            var sb = new StringBuilder(Longueur);
            foreach (byte b in o) sb.Append(Alphabet[b & 31]);
            return sb.ToString();
        }

        // « k7qm2-xpa9r » -> « K7QM2XPA9R » ; null si ce n'est pas un code.
        public static string Normaliser(string s)
        {
            if (string.IsNullOrWhiteSpace(s)) return null;
            var sb = new StringBuilder();
            foreach (char c in s.Trim().ToUpperInvariant())
            {
                if (c == ' ' || c == '-' || c == '.' || c == '_') continue;
                if (Alphabet.IndexOf(c) < 0) return null;
                sb.Append(c);
            }
            return sb.Length == Longueur ? sb.ToString() : null;
        }

        public static string Afficher(string code)
        {
            return code != null && code.Length == Longueur ? code.Substring(0, 5) + "-" + code.Substring(5) : (code ?? "");
        }

        // La clé tirée du code (lente exprès : un code volé à l'écoute ne se devine pas).
        public static byte[] Cle(string code, byte[] sel)
        {
            using (var k = new Rfc2898DeriveBytes(Encoding.ASCII.GetBytes(code), sel, Iterations, HashAlgorithmName.SHA256)) return k.GetBytes(32);
        }

        // Gardé dans les réglages chiffré pour ce compte Windows (DPAPI) : illisible ailleurs.
        public static string Proteger(string texte)
        {
            if (string.IsNullOrEmpty(texte)) return "";
            try { return Convert.ToBase64String(ProtectedData.Protect(Encoding.UTF8.GetBytes(texte), Entropie, DataProtectionScope.CurrentUser)); }
            catch (Exception e) { Journal.Erreur("Code non protégé", e); return ""; }
        }

        public static string Lire(string protege)
        {
            if (string.IsNullOrEmpty(protege)) return "";
            try { return Encoding.UTF8.GetString(ProtectedData.Unprotect(Convert.FromBase64String(protege), Entropie, DataProtectionScope.CurrentUser)); }
            catch { return ""; }
        }
    }

    // Ce que les deux côtés calculent pareil : signatures, clés de chiffrement, adresses admises.
    static class Protocole
    {
        public const string Nom = "HNH-PARTAGE";
        public const int Version = 2;
        public static string Entete { get { return Nom + " " + Version; } }
        static string Marque { get { return Nom + "/" + Version + "|"; } }

        public static byte[] Octets(int n)
        {
            var o = new byte[n];
            using (var g = new RNGCryptoServiceProvider()) g.GetBytes(o);
            return o;
        }

        public static string Alea() { return Texte.Hex(Octets(16)); }

        // « longueur » chiffres hexadécimaux en minuscules.
        public static bool Hex(string s, int longueur)
        {
            if (s == null || s.Length != longueur) return false;
            foreach (char c in s) if (!((c >= '0' && c <= '9') || (c >= 'a' && c <= 'f'))) return false;
            return true;
        }

        public static byte[] DeHex(string s)
        {
            var o = new byte[s.Length / 2];
            for (int i = 0; i < o.Length; i++) o[i] = byte.Parse(s.Substring(2 * i, 2), NumberStyles.HexNumber, CultureInfo.InvariantCulture);
            return o;
        }

        public static string B64(string s) { return string.IsNullOrEmpty(s) ? "-" : Convert.ToBase64String(Encoding.UTF8.GetBytes(s)); }

        public static string DeB64(string s)
        {
            if (s == "-") return "";
            try { return Encoding.UTF8.GetString(Convert.FromBase64String(s)); }
            catch { return null; }
        }

        static string Mac(byte[] cle, string texte)
        {
            using (var h = new HMACSHA256(cle)) return Texte.Hex(h.ComputeHash(Encoding.UTF8.GetBytes(texte)));
        }

        // La clé d'une connexion : tirée de la clé du code et du secret Diffie-Hellman de cette
        // connexion (« ec » : la clé publique du client, « es » : celle du serveur). Sans ce
        // secret, ce qu'on a vu passer ne permet pas d'essayer des codes.
        public static byte[] CleSession(byte[] cleCode, string sel, string ns, string nc, string ec, string es, byte[] secret)
        {
            using (var h = new HMACSHA256(cleCode))
                return h.ComputeHash(Encoding.UTF8.GetBytes(Marque + "session|" + sel + "|" + ns + "|" + nc + "|" + ec + "|" + es + "|" + Texte.Hex(secret).ToLowerInvariant()));
        }

        // (« cle » : la clé de la connexion, CleSession.)
        public static string MacDemande(byte[] cle, string sel, string ns, string nc, string verbe, string arg, string pos)
        {
            return Mac(cle, Marque + "client|" + sel + "|" + ns + "|" + nc + "|" + verbe + "|" + arg + "|" + pos);
        }

        public static string MacReponse(byte[] cle, string sel, string ns, string nc, string verbe, string arg, string pos, long longueur, string shaCorps)
        {
            return Mac(cle, Marque + "serveur|" + sel + "|" + ns + "|" + nc + "|" + verbe + "|" + arg + "|" + pos + "|" + longueur.ToString(CultureInfo.InvariantCulture) + "|" + shaCorps);
        }

        public static byte[] CleChiffre(byte[] cle, string ns, string nc)
        {
            using (var h = new HMACSHA256(cle)) return h.ComputeHash(Encoding.UTF8.GetBytes(Marque + "chiffre|" + ns + "|" + nc));
        }

        // Comparaison en temps constant : une signature ne se devine pas caractère par caractère.
        public static bool Egaux(string a, string b)
        {
            if (a == null || b == null || a.Length != b.Length) return false;
            int d = 0;
            for (int i = 0; i < a.Length; i++) d |= a[i] ^ b[i];
            return d == 0;
        }

        // Les adresses du réseau de la maison (et de ce PC) : 10/8, 172.16/12, 192.168/16,
        // 169.254/16, et en IPv6 les adresses de lien (fe80::/10) et locales (fc00::/7).
        public static bool AdresseAdmise(IPAddress ip)
        {
            if (ip == null) return false;
            if (ip.IsIPv4MappedToIPv6) ip = ip.MapToIPv4();
            if (IPAddress.IsLoopback(ip)) return true;
            byte[] o = ip.GetAddressBytes();
            if (ip.AddressFamily == AddressFamily.InterNetwork)
                return o[0] == 10 || (o[0] == 172 && o[1] >= 16 && o[1] <= 31) || (o[0] == 192 && o[1] == 168) || (o[0] == 169 && o[1] == 254);
            if (ip.AddressFamily == AddressFamily.InterNetworkV6)
                return ip.IsIPv6LinkLocal || (o[0] & 0xFE) == 0xFC;
            return false;
        }

        // Les adresses de ce PC sur le réseau de la maison (pour les montrer) : d'abord celles
        // des cartes qui mènent à la box, sans les cartes de VPN.
        public static List<string> AdressesIci()
        {
            var l = new List<string>();
            foreach (CarteReseau c in Reseaux.Cartes().Where(k => k.Vpn == null).OrderBy(k => k.Passerelle ? 0 : 1))
                foreach (CarteReseau.Adresse a in c.Adresses)
                    if (a.Ip.AddressFamily == AddressFamily.InterNetwork && AdresseAdmise(a.Ip) && !IPAddress.IsLoopback(a.Ip)) l.Add(a.Ip.ToString());
            return l.Distinct().ToList();
        }
    }

    // Une clé Diffie-Hellman (courbe P-256) tirée pour une seule connexion, puis jetée. Le
    // secret que les deux PC en tirent ne se calcule pas à partir de ce qui passe sur le réseau.
    sealed class Ephemere : IDisposable
    {
        // P-256 : p = 2^256 - 2^224 + 2^192 + 2^96 - 1 ; y² = x³ - 3x + b.
        static readonly BigInteger P = BigInteger.Parse("0FFFFFFFF00000001000000000000000000000000FFFFFFFFFFFFFFFFFFFFFFFF", NumberStyles.HexNumber, CultureInfo.InvariantCulture);
        static readonly BigInteger B = BigInteger.Parse("05AC635D8AA3A93E7B3EBBD55769886BC651D06B0CC53B0F63BCE3C3E27D2604B", NumberStyles.HexNumber, CultureInfo.InvariantCulture);
        public const int TailleBlob = 72;     // « ECK1 », 32 (longueur d'une coordonnée), X, Y

        readonly ECDiffieHellmanCng ec;
        public readonly string Publique;      // en base64, telle qu'elle passe sur le réseau

        public Ephemere()
        {
            ec = new ECDiffieHellmanCng(256);
            ec.KeyDerivationFunction = ECDiffieHellmanKeyDerivationFunction.Hash;
            ec.HashAlgorithm = CngAlgorithm.Sha256;
            Publique = Convert.ToBase64String(ec.PublicKey.ToByteArray());
        }

        // Le secret commun (SHA-256 du point commun) ; null si la clé de l'autre est illisible
        // ou n'est pas un point de la courbe.
        public byte[] Secret(string autre)
        {
            byte[] blob = Lire(autre);
            if (blob == null) return null;
            using (CngKey k = CngKey.Import(blob, CngKeyBlobFormat.EccPublicBlob)) return ec.DeriveKeyMaterial(k);
        }

        // Une clé publique reçue : base64, 72 octets, en-tête « ECK1 » + 32, et un point de P-256
        // (vérifié ici, en plus de Windows : une clé hors de la courbe ne sert jamais).
        public static byte[] Lire(string b64)
        {
            if (string.IsNullOrEmpty(b64) || b64.Length > 200) return null;
            byte[] o;
            try { o = Convert.FromBase64String(b64); } catch { return null; }
            if (o.Length != TailleBlob || o[0] != 0x45 || o[1] != 0x43 || o[2] != 0x4B || o[3] != 0x31 || o[4] != 32 || o[5] != 0 || o[6] != 0 || o[7] != 0) return null;
            return SurLaCourbe(o) ? o : null;
        }

        static BigInteger Entier(byte[] t, int debut)
        {
            var o = new byte[33];                       // petit-boutiste, un zéro de plus : positif
            for (int i = 0; i < 32; i++) o[i] = t[debut + 31 - i];
            return new BigInteger(o);
        }

        public static bool SurLaCourbe(byte[] blob)
        {
            BigInteger x = Entier(blob, 8), y = Entier(blob, 40);
            if (x >= P || y >= P) return false;
            BigInteger gauche = BigInteger.ModPow(y, 2, P);
            BigInteger droite = ((BigInteger.ModPow(x, 3, P) - 3 * x + B) % P + P) % P;
            return gauche == droite;
        }

        public void Dispose() { ec.Dispose(); }
    }

    // Une carte réseau de ce PC, telle que Windows la donne : ses adresses (avec la longueur de
    // leur préfixe), et le VPN qu'elle est, s'il y en a un.
    sealed class CarteReseau
    {
        public sealed class Adresse { public IPAddress Ip; public int Prefixe; }
        public string Nom = "", Description = "";
        public string Vpn;                     // null : une carte de la maison ; sinon le nom du VPN
        public int Index4 = -1;                // son numéro pour IPv4 (-1 : pas d'IPv4)
        public bool Passerelle;                // elle mène à la box (une passerelle par défaut)
        public readonly List<Adresse> Adresses = new List<Adresse>();

        public bool Possede(IPAddress ip)
        {
            ip = Reseaux.Propre(ip);
            return ip != null && Adresses.Any(a => a.Ip.Equals(ip) || (a.Ip.AddressFamily == AddressFamily.InterNetworkV6 && ip.AddressFamily == AddressFamily.InterNetworkV6 && SansZone(a.Ip).Equals(SansZone(ip))));
        }

        // L'adresse est-elle sur le même réseau qu'une adresse de cette carte (même préfixe) ?
        public bool SurLeLien(IPAddress ip)
        {
            ip = Reseaux.Propre(ip);
            if (ip == null) return false;
            byte[] b = ip.GetAddressBytes();
            foreach (Adresse a in Adresses)
            {
                if (a.Ip.AddressFamily != ip.AddressFamily || a.Prefixe <= 0) continue;
                byte[] c = a.Ip.GetAddressBytes();
                int bits = Math.Min(a.Prefixe, c.Length * 8);
                bool pareil = true;
                for (int i = 0; i < bits && pareil; i++)
                    if (((b[i / 8] >> (7 - i % 8)) & 1) != ((c[i / 8] >> (7 - i % 8)) & 1)) pareil = false;
                if (pareil) return true;
            }
            return false;
        }

        static IPAddress SansZone(IPAddress ip) { return new IPAddress(ip.GetAddressBytes()); }
    }

    // Les cartes réseau de ce PC, et par où passe une adresse : la maison, Radmin VPN, ou rien.
    static class Reseaux
    {
        // Les VPN reconnus à leur carte (description ou nom, sans tenir compte des majuscules).
        static readonly string[][] Connus =
        {
            new[] { "Radmin VPN", "Radmin VPN" }, new[] { "Tailscale", "Tailscale" }, new[] { "ZeroTier", "ZeroTier" },
            new[] { "Hamachi", "Hamachi" }, new[] { "WireGuard", "WireGuard" }, new[] { "Wintun", "un VPN (Wintun)" },
            new[] { "TAP-Windows", "OpenVPN" }, new[] { "OpenVPN", "OpenVPN" }, new[] { "NordLynx", "NordVPN" },
            new[] { "ProtonVPN", "ProtonVPN" }, new[] { "Mullvad", "Mullvad" }, new[] { "Cloudflare WARP", "Cloudflare WARP" },
            new[] { "AnyConnect", "Cisco AnyConnect" }, new[] { "Fortinet", "FortiClient" }, new[] { "PANGP", "GlobalProtect" },
            new[] { "SonicWall", "SonicWall" }, new[] { "Juniper", "Juniper" }, new[] { "Check Point", "Check Point" },
            new[] { "Windscribe", "Windscribe" }, new[] { "Surfshark", "Surfshark" }, new[] { "ExpressVPN", "ExpressVPN" },
            new[] { "CyberGhost", "CyberGhost" }, new[] { "Private Internet Access", "PIA" }
        };

        // Les VPN par lesquels on peut permettre le partage (un seul pour l'instant).
        public const string Radmin = "Radmin VPN";
        public static readonly string[] Possibles = { Radmin };

        // (Essais : des cartes inventées à la place de celles de ce PC.)
        public static List<CarteReseau> CartesEssai;

        static List<CarteReseau> cache;
        static DateTime cacheQuand;
        static readonly object verrou = new object();

        public static IPAddress Propre(IPAddress ip)
        {
            if (ip == null) return null;
            return ip.IsIPv4MappedToIPv6 ? ip.MapToIPv4() : ip;
        }

        public static string VpnDe(string nom, string description, NetworkInterfaceType type)
        {
            foreach (string[] v in Connus)
                if ((description ?? "").IndexOf(v[0], StringComparison.OrdinalIgnoreCase) >= 0 || (nom ?? "").IndexOf(v[0], StringComparison.OrdinalIgnoreCase) >= 0) return v[1];
            if (type == NetworkInterfaceType.Ppp || type == NetworkInterfaceType.Tunnel) return "un VPN ou un tunnel";
            return null;
        }

        // Les cartes en marche (relues au plus toutes les 5 secondes).
        public static List<CarteReseau> Cartes()
        {
            List<CarteReseau> e = CartesEssai;
            if (e != null) return e;
            lock (verrou)
            {
                if (cache != null && (DateTime.UtcNow - cacheQuand).TotalSeconds < 5) return cache;
                var l = new List<CarteReseau>();
                try
                {
                    foreach (NetworkInterface n in NetworkInterface.GetAllNetworkInterfaces())
                    {
                        if (n.OperationalStatus != OperationalStatus.Up || n.NetworkInterfaceType == NetworkInterfaceType.Loopback) continue;
                        var c = new CarteReseau { Nom = n.Name ?? "", Description = n.Description ?? "", Vpn = VpnDe(n.Name, n.Description, n.NetworkInterfaceType) };
                        IPInterfaceProperties p = n.GetIPProperties();
                        try { IPv4InterfaceProperties v4 = p.GetIPv4Properties(); if (v4 != null) c.Index4 = v4.Index; } catch { }
                        try { c.Passerelle = p.GatewayAddresses.Any(g => g.Address != null && !g.Address.Equals(IPAddress.Any) && !g.Address.Equals(IPAddress.IPv6Any)); } catch { }
                        foreach (UnicastIPAddressInformation u in p.UnicastAddresses)
                        {
                            int prefixe = 0;
                            try { prefixe = u.PrefixLength; } catch { }
                            c.Adresses.Add(new CarteReseau.Adresse { Ip = u.Address, Prefixe = prefixe });
                        }
                        l.Add(c);
                    }
                }
                catch (Exception x) { Journal.Erreur("Cartes réseau illisibles", x); }
                cache = l;
                cacheQuand = DateTime.UtcNow;
                return l;
            }
        }

        // Par où arrive une connexion, vue du PC qui partage : « » la maison, « Radmin VPN » ce
        // VPN (s'il est dans « permis »), null refusée. « locale » : l'adresse de ce PC où elle
        // arrive (elle dit la carte) ; null si on ne la connaît pas.
        public static string Classer(IPAddress distant, IPAddress locale, ICollection<string> permis)
        {
            distant = Propre(distant);
            if (distant == null) return null;
            if (IPAddress.IsLoopback(distant)) return "";
            CarteReseau carte = locale == null ? null : Cartes().FirstOrDefault(k => k.Possede(locale));
            return ClasserPar(distant, carte, permis);
        }

        // Pareil, la carte donnée par son numéro IPv4 (une question reçue en UDP).
        public static string ClasserParIndex(IPAddress distant, int index4, ICollection<string> permis)
        {
            distant = Propre(distant);
            if (distant == null) return null;
            if (IPAddress.IsLoopback(distant)) return "";
            return ClasserPar(distant, Cartes().FirstOrDefault(k => k.Index4 == index4), permis);
        }

        static string ClasserPar(IPAddress distant, CarteReseau carte, ICollection<string> permis)
        {
            if (carte != null && carte.Vpn != null)
                return permis != null && permis.Contains(carte.Vpn) && carte.SurLeLien(distant) ? carte.Vpn : null;
            // Une carte de la maison (ou inconnue) : les adresses privées, comme toujours.
            return Protocole.AdresseAdmise(distant) ? "" : null;
        }

        // Vu du PC qui prend ses mises à jour : peut-on demander à cette adresse ? « » la maison,
        // le nom du VPN par lequel elle passe, null non.
        public static string Joignable(IPAddress ip)
        {
            ip = Propre(ip);
            if (ip == null) return null;
            if (IPAddress.IsLoopback(ip)) return "";
            foreach (CarteReseau c in Cartes())
                if (c.Vpn != null && Possibles.Contains(c.Vpn) && c.SurLeLien(ip)) return c.Vpn;
            return Protocole.AdresseAdmise(ip) ? "" : null;
        }

        // Le jeu (règle 22) : à la maison, par une carte de la maison, vers une adresse privée de son
        // réseau (le même sous-réseau que cette carte) ; à distance, par Radmin VPN, vers une
        // adresse de ce réseau. Jamais par un autre VPN ni Internet. Vu du PC qui le prend :
        public static bool JeuJoignable(IPAddress ip)
        {
            ip = Propre(ip);
            if (ip == null) return false;
            if (IPAddress.IsLoopback(ip)) return true;   // (ce PC lui-même : les essais)
            List<CarteReseau> cartes = Cartes();
            if (cartes.Any(c => c.Vpn != null && Possibles.Contains(c.Vpn) && c.SurLeLien(ip))) return true;
            if (!Protocole.AdresseAdmise(ip)) return false;
            if (cartes.Any(c => c.Vpn != null && c.SurLeLien(ip))) return false;
            return cartes.Any(c => c.Vpn == null && c.SurLeLien(ip));
        }

        // … et vu du PC qui le partage : « locale », l'adresse de ce PC où la connexion arrive (la carte).
        // (Que Radmin VPN soit permis sur ce PC, c'est Classer qui le dit, avant.)
        public static bool JeuPermis(IPAddress distant, IPAddress locale)
        {
            distant = Propre(distant);
            if (distant == null) return false;
            if (IPAddress.IsLoopback(distant)) return true;
            CarteReseau carte = locale == null ? null : Cartes().FirstOrDefault(k => k.Possede(locale));
            if (carte == null) return false;
            if (carte.Vpn != null) return Possibles.Contains(carte.Vpn) && carte.SurLeLien(distant);
            return Protocole.AdresseAdmise(distant) && carte.SurLeLien(distant);
        }

        // Les adresses IPv4 de ce PC sur un VPN (pour les montrer).
        public static List<string> AdressesVpn(string vpn)
        {
            return Cartes().Where(c => c.Vpn == vpn).SelectMany(c => c.Adresses).Where(a => a.Ip.AddressFamily == AddressFamily.InterNetwork).Select(a => a.Ip.ToString()).Distinct().ToList();
        }

        public static bool A(string vpn) { return Cartes().Any(c => c.Vpn == vpn); }
    }

    // Une connexion : des lignes de texte, puis des octets, lus dans le même tampon.
    sealed class Liaison : IDisposable
    {
        readonly TcpClient client;
        readonly NetworkStream flux;
        readonly byte[] tampon = new byte[64 * 1024];
        int debut, fin;
        public readonly IPAddress Distant;

        public Liaison(TcpClient c)
        {
            client = c;
            client.NoDelay = true;
            flux = c.GetStream();
            try
            {
                var p = c.Client.RemoteEndPoint as IPEndPoint;
                if (p != null) Distant = p.Address.IsIPv4MappedToIPv6 ? p.Address.MapToIPv4() : p.Address;
            }
            catch { }
        }

        // Délai d'attente de chaque lecture et de chaque envoi, en millisecondes.
        public int Delai { set { client.ReceiveTimeout = value; client.SendTimeout = value; } }

        bool Remplir()
        {
            debut = 0;
            fin = flux.Read(tampon, 0, tampon.Length);
            if (fin > 0) return true;
            fin = 0;
            return false;
        }

        // Une ligne sans sa fin ; null si la connexion se ferme avant.
        public string LireLigne()
        {
            var sb = new StringBuilder();
            while (true)
            {
                if (debut >= fin && !Remplir()) return null;
                byte b = tampon[debut++];
                if (b == 10) return sb.ToString();
                if (b == 13) continue;
                if (b < 32 || b > 126) throw new IOException("ligne illisible");
                if (sb.Length >= 8192) throw new IOException("ligne trop longue");
                sb.Append((char)b);
            }
        }

        public int Lire(byte[] t, int o, int n)
        {
            if (debut >= fin && !Remplir()) return 0;
            int k = Math.Min(n, fin - debut);
            Buffer.BlockCopy(tampon, debut, t, o, k);
            debut += k;
            return k;
        }

        public void EcrireLigne(string s)
        {
            byte[] o = Encoding.ASCII.GetBytes(s + "\n");
            flux.Write(o, 0, o.Length);
        }

        public void Ecrire(byte[] t, int o, int n) { flux.Write(t, o, n); }

        public void Dispose()
        {
            try { flux.Dispose(); } catch { }
            try { client.Close(); } catch { }
        }
    }

    // AES-256 en mode compteur : le même flux de clé des deux côtés, octet pour octet, sans
    // bourrage (ce qui passe sur le réseau a exactement la taille du fichier).
    sealed class Ctr : IDisposable
    {
        const int Avance = 256 * 1024;
        readonly AesCng aes;
        readonly ICryptoTransform ecb;
        readonly byte[] compteurs = new byte[Avance], flux = new byte[Avance];
        int pos = Avance;
        ulong bloc;

        public Ctr(byte[] cle)
        {
            aes = new AesCng();
            aes.KeySize = 256;
            aes.Mode = CipherMode.ECB;
            aes.Padding = PaddingMode.None;
            aes.Key = cle;
            ecb = aes.CreateEncryptor();
        }

        public void Appliquer(byte[] t, int debut, int n)
        {
            int i = 0;
            while (i < n)
            {
                if (pos >= Avance) Remplir();
                int k = Math.Min(n - i, Avance - pos);
                int a = debut + i;
                for (int j = 0; j < k; j++) t[a + j] ^= flux[pos + j];
                pos += k;
                i += k;
            }
        }

        // Les blocs de compteur (8 octets nuls, puis le numéro du bloc en gros-boutiste), chiffrés.
        void Remplir()
        {
            for (int b = 0; b < Avance / 16; b++)
            {
                ulong c = bloc++;
                int o = b * 16 + 15;
                for (int x = 0; x < 8; x++) { compteurs[o - x] = (byte)c; c >>= 8; }
            }
            int fait = ecb.TransformBlock(compteurs, 0, Avance, flux, 0);
            if (fait != Avance) throw new CryptographicException("chiffrement incomplet (" + fait + " octets)");
            pos = 0;
        }

        public void Dispose()
        {
            ecb.Dispose();
            aes.Dispose();
        }
    }

    // ---------- Côté du PC qui prend les mises à jour ----------

    sealed class PcPartage
    {
        public string Nom = "", Ip = "";
        public int Port;
        public string Par = "";               // « » : la maison ; sinon le VPN (« Radmin VPN »)
        public string Texte
        {
            get
            {
                string qui = Nom.Length > 0 ? Nom : (Par.Length > 0 ? "Un PC de ton réseau " + Par : "Un PC");
                return qui + " (" + Ip + (Port != AdresseReseau.PortParDefaut ? ", port " + Port : "") + (Par.Length > 0 ? ", par " + Par : "") + ")";
            }
        }
        // (Par un VPN, l'adresse : le nom d'un PC d'une autre maison ne se trouve pas.)
        public string Adresse { get { return AdresseReseau.Ecrire(Nom.Length > 0 && Par.Length == 0 ? Nom : Ip, Port); } }
    }

    // Trouver les PC qui partagent : une question envoyée à tout le réseau de la maison (UDP),
    // et à celui de Radmin VPN si ce PC y est, à laquelle chacun répond par son nom et son port
    // (par Radmin VPN, sans son nom).
    static class Decouverte
    {
        // (Essais : à qui poser la question, au lieu de tout le réseau.)
        public static IPEndPoint[] CiblesEssai;

        public static List<PcPartage> Chercher(int port, int attenteMs)
        {
            var trouves = new List<PcPartage>();
            // (1.5.3, décision I : plus aucune recherche des PC sur le réseau ; EntrePc.)
            if (!EntrePc.Permis) return trouves;
            var cibles = new List<IPEndPoint>();
            if (CiblesEssai != null) cibles.AddRange(CiblesEssai);
            else
            {
                cibles.Add(new IPEndPoint(IPAddress.Broadcast, port));
                foreach (IPAddress b in Diffusions()) cibles.Add(new IPEndPoint(b, port));
            }
            bool boucle = cibles.All(c => IPAddress.IsLoopback(c.Address));
            try
            {
                using (var u = new UdpClient(new IPEndPoint(boucle ? IPAddress.Loopback : IPAddress.Any, 0)))
                {
                    u.EnableBroadcast = true;
                    byte[] q = Encoding.ASCII.GetBytes(Protocole.Nom + " ?\n");
                    foreach (IPEndPoint c in cibles) { try { u.Send(q, q.Length, c); } catch { } }
                    DateTime fin = DateTime.UtcNow.AddMilliseconds(attenteMs);
                    while (true)
                    {
                        int reste = (int)(fin - DateTime.UtcNow).TotalMilliseconds;
                        if (reste <= 0) break;
                        u.Client.ReceiveTimeout = Math.Max(50, reste);
                        var de = new IPEndPoint(IPAddress.Any, 0);
                        byte[] r;
                        try { r = u.Receive(ref de); }
                        catch (SocketException) { if (DateTime.UtcNow >= fin) break; Thread.Sleep(20); continue; }
                        string par = Reseaux.Joignable(de.Address);
                        if (par == null) continue;
                        string[] p = Encoding.ASCII.GetString(r).Trim().Split(' ');
                        int pt;
                        if (p.Length != 4 || p[0] != Protocole.Nom || p[1] != Protocole.Version.ToString(CultureInfo.InvariantCulture)
                            || !int.TryParse(p[2], NumberStyles.None, CultureInfo.InvariantCulture, out pt) || pt < 1 || pt > 65535) continue;
                        string nom = Protocole.DeB64(p[3]) ?? "";
                        if (!AdresseReseau.HoteValide(nom)) nom = "";
                        IPAddress ip = Reseaux.Propre(de.Address);
                        if (trouves.Any(x => x.Ip == ip.ToString() && x.Port == pt)) continue;
                        trouves.Add(new PcPartage { Nom = nom, Ip = ip.ToString(), Port = pt, Par = par });
                    }
                }
            }
            catch (Exception e) { Journal.Erreur("Recherche des PC qui partagent", e); }
            Journal.Info("Recherche des PC qui partagent : " + (trouves.Count == 0 ? "aucun" : string.Join(", ", trouves.Select(x => x.Texte))));
            return trouves;
        }

        // L'adresse de diffusion de chaque réseau de la maison où ce PC est branché, et de celui
        // de Radmin VPN (une carte de VPN inconnue n'est pas questionnée).
        static List<IPAddress> Diffusions()
        {
            var l = new List<IPAddress>();
            foreach (CarteReseau c in Reseaux.Cartes())
            {
                bool vpnPermis = c.Vpn != null && Reseaux.Possibles.Contains(c.Vpn);
                if (c.Vpn != null && !vpnPermis) continue;
                foreach (CarteReseau.Adresse u in c.Adresses)
                {
                    if (u.Ip.AddressFamily != AddressFamily.InterNetwork || u.Prefixe <= 0 || u.Prefixe > 30) continue;
                    if (!vpnPermis && !Protocole.AdresseAdmise(u.Ip)) continue;
                    byte[] a = u.Ip.GetAddressBytes(), b = new byte[4];
                    uint masque = u.Prefixe >= 32 ? 0xFFFFFFFFu : ~(0xFFFFFFFFu >> u.Prefixe);
                    for (int i = 0; i < 4; i++) b[i] = (byte)(a[i] | ~(byte)(masque >> (24 - 8 * i)));
                    var d = new IPAddress(b);
                    if (!l.Contains(d)) l.Add(d);
                }
            }
            return l;
        }
    }

    // Une demande faite, et ce qu'il faut pour lire sa réponse.
    sealed class EchangeReseau : IDisposable
    {
        public Liaison L;
        public byte[] Cle, CleChiffre;
        public string Sel, Ns, Nc, Verbe, Arg, Pos, MacServeur;
        public long Longueur;
        public void Dispose() { if (L != null) L.Dispose(); }
    }

    // Une source sur un autre PC de la maison, qui partage ses mises à jour (ServeurPartage).
    sealed class SourceReseau : ISourceFichiers
    {
        public const int DelaiConnexion = 2500;
        public readonly string Hote;
        public readonly int Port;
        readonly string code;
        readonly string ipConnue;
        readonly object verrou = new object();
        byte[] cle;
        string selCle;
        IPEndPoint derniere;
        Dictionary<string, long> tailles;
        public Suivi Suivi;                    // (si donné : où en est le PC qui partage quand il prépare sa liste)
        public string NomAnnonce = "";         // le nom que donne le PC qui partage
        public bool RepondMaisOccupe;          // il répond, mais n'envoie rien (le jeu y tourne)
        public volatile string DernierRefus = "";   // le dernier refus du PC qui partage (« CODE », « JEU »…)

        public SourceReseau(string hote, int port, string code, string ipConnue = "")
        {
            Hote = hote ?? "";
            Port = port;
            this.code = CodePartage.Normaliser(code) ?? "";
            this.ipConnue = ipConnue ?? "";
        }

        public string Description
        {
            get
            {
                IPAddress ip;
                string par = IPAddress.TryParse(Hote, out ip) ? Reseaux.Joignable(ip) : "";
                return Hote + (string.IsNullOrEmpty(par) ? " (réseau de la maison)" : " (par " + par + ")");
            }
        }

        public string DerniereIp { get { lock (verrou) return derniere == null ? "" : derniere.Address.ToString(); } }

        // Le jeu peut-il venir de ce PC par où on le joint (la maison ou Radmin VPN, règle 22) ?
        public bool JeuParIci
        {
            get
            {
                IPEndPoint d;
                lock (verrou) d = derniere;
                IPAddress ip;
                return d != null ? Reseaux.JeuJoignable(d.Address) : IPAddress.TryParse(Hote, out ip) && Reseaux.JeuJoignable(ip);
            }
        }

        public bool EstJoignable(out string raison)
        {
            raison = null;
            RepondMaisOccupe = false;
            DernierRefus = "";
            if (!AdresseReseau.HoteValide(Hote)) { raison = "l'adresse de la source est illisible"; return false; }
            try
            {
                object o = Json.Lire(Encoding.UTF8.GetString(Corps("BONJOUR", "-")));
                NomAnnonce = Json.Txt(o, "nom", "") ?? "";
                if (Json.Bool(o, "jeu") == true)
                {
                    RepondMaisOccupe = true;
                    raison = "le jeu tourne sur " + Hote + " : rien n'est envoyé pendant une partie";
                    return false;
                }
                return true;
            }
            catch (Exception e) { raison = e.Message; return false; }
        }

        public string LireManifeste()
        {
            string texte = Encoding.UTF8.GetString(Corps("MANIFESTE", "-"));
            // (Le jeu ne se prend que par la maison ou Radmin VPN : sinon il est retiré de la liste, même si un PC en 1.4.0 l'y met.)
            if (!JeuParIci) { try { texte = Manifeste.SansLeJeu(texte); } catch (FormatException) { } }
            try
            {
                Manifeste m = Manifeste.Lire(texte);
                var t = new Dictionary<string, long>(StringComparer.OrdinalIgnoreCase);
                foreach (FichierManifeste f in m.Fichiers) t[f.CheminDansSource] = f.Taille;
                if (m.AUnLauncher) t[m.LauncherFichier] = m.LauncherTaille;
                lock (verrou) tailles = t;
            }
            catch { }
            return texte;
        }

        public Stream Ouvrir(string cheminRelatif, long position)
        {
            if (Manifeste.EstDuJeu(cheminRelatif) && !JeuParIci) throw new IOException(Manifeste.JeuParLeReseau);
            string arg = Protocole.B64(cheminRelatif);
            EchangeReseau x = Demander("FICHIER", arg, position.ToString(CultureInfo.InvariantCulture));
            try
            {
                if (!Protocole.Egaux(Protocole.MacReponse(x.Cle, x.Sel, x.Ns, x.Nc, x.Verbe, x.Arg, x.Pos, x.Longueur, "-"), x.MacServeur)) throw Imposteur();
                return new FluxReseau(x, Hote);
            }
            catch
            {
                x.Dispose();
                throw;
            }
        }

        // La dernière publication signée de HNH build que garde ce PC (1.5.0) : son nom, son manifeste, sa signature.
        // C'est MajDepot qui contrôle la signature (clé HNH-Publication) et chaque empreinte : ce PC ne fait que porter.
        public PublicationDistante Publication()
        {
            object o = Json.Lire(Encoding.UTF8.GetString(Corps("PUBLICATION", "-")));
            string nom = Json.Txt(o, "nom", "") ?? "", sig = Json.Txt(o, "signature", "") ?? "";
            return new PublicationDistante { Nom = nom, Manifeste = Convert.FromBase64String(Json.Txt(o, "manifeste", "") ?? ""), Signature = sig.Length > 0 ? Convert.FromBase64String(sig) : null };
        }

        // Un contenu de cette publication, nommé par son empreinte, lu à partir de « position » (reprise).
        public Stream Contenu(string publication, string sha256, long position)
        {
            string arg = Protocole.B64(publication + "/" + sha256);
            EchangeReseau x = Demander("CONTENU", arg, position.ToString(CultureInfo.InvariantCulture));
            try
            {
                if (!Protocole.Egaux(Protocole.MacReponse(x.Cle, x.Sel, x.Ns, x.Nc, x.Verbe, x.Arg, x.Pos, x.Longueur, "-"), x.MacServeur)) throw Imposteur();
                return new FluxReseau(x, Hote);
            }
            catch
            {
                x.Dispose();
                throw;
            }
        }

        public long Taille(string cheminRelatif)
        {
            long t;
            lock (verrou) return tailles != null && tailles.TryGetValue(cheminRelatif, out t) ? t : -1;
        }

        IOException Imposteur()
        {
            return new IOException("le PC qui répond pour " + Hote + " ne connaît pas le code : sa réponse est refusée (ce n'est peut-être pas ton PC)");
        }

        // Une demande dont la réponse est courte (BONJOUR, MANIFESTE) : lue en entier, déchiffrée,
        // et rendue seulement si sa signature est celle du PC qui a le code.
        byte[] Corps(string verbe, string arg)
        {
            using (EchangeReseau x = Demander(verbe, arg, "-"))
            {
                if (x.Longueur < 0 || x.Longueur > 512L * 1024 * 1024) throw new IOException(Hote + " annonce une réponse de taille impossible");
                var corps = new byte[x.Longueur];
                int lu = 0;
                while (lu < corps.Length)
                {
                    int n = x.L.Lire(corps, lu, corps.Length - lu);
                    if (n <= 0) throw new IOException("la liaison avec " + Hote + " s'est coupée");
                    lu += n;
                }
                using (var c = new Ctr(x.CleChiffre)) c.Appliquer(corps, 0, corps.Length);
                if (!Protocole.Egaux(Protocole.MacReponse(x.Cle, x.Sel, x.Ns, x.Nc, verbe, arg, x.Pos, corps.Length, Hachage.Octets(corps)), x.MacServeur)) throw Imposteur();
                return corps;
            }
        }

        // Se connecte, se présente, fait la demande signée et lit l'en-tête de la réponse.
        EchangeReseau Demander(string verbe, string arg, string pos)
        {
            if (code.Length == 0) throw new IOException("le code de " + Hote + " n'est pas connu sur ce PC : choisis à nouveau ce PC et tape le code qu'il affiche");
            var x = new EchangeReseau { Verbe = verbe, Arg = arg, Pos = pos };
            try
            {
                try
                {
                    x.L = new Liaison(Connecter());
                    x.L.Delai = 30000;
                    byte[] cleCode;
                    using (var eph = new Ephemere())
                    {
                        string accueil;
                        // (Un PC qui n'accepte pas celui-ci coupe aussitôt : selon le moment, la connexion
                        // se ferme ou se rompt ; les deux disent la même chose.)
                        try
                        {
                            x.L.EcrireLigne(Protocole.Entete + " " + eph.Publique);
                            accueil = x.L.LireLigne();
                        }
                        catch (IOException) { accueil = null; }
                        if (accueil == null) throw new IOException(Hote + " a fermé la connexion (son partage n'accepte peut-être pas ce PC : par Radmin VPN, il faut l'avoir permis sur " + Hote + ")");
                        string[] a = accueil.Split(' ');
                        int attente;
                        if (a.Length == 4 && a[0] == Protocole.Nom && a[2] == "REFUS" && int.TryParse(a[3], out attente))
                            throw new IOException("trop de codes faux : " + Hote + " refuse ce PC pendant encore " + Texte.Duree(attente));
                        if (a.Length >= 3 && a[0] == "ERR") throw Refus(a);
                        if (a.Length != 6 || a[0] != Protocole.Nom || a[1] != Protocole.Version.ToString(CultureInfo.InvariantCulture) || !Protocole.Hex(a[2], 32) || !Protocole.Hex(a[3], 32))
                            throw new IOException(Hote + " ne parle pas comme un launcher HNH de la même version (mets les deux launchers à jour)");
                        x.Sel = a[2];
                        x.Ns = a[3];
                        byte[] secret = eph.Secret(a[4]);
                        if (secret == null) throw new IOException(Hote + " a envoyé une clé de connexion illisible : sa réponse est refusée");
                        lock (verrou)
                        {
                            if (cle == null || selCle != x.Sel) { cle = CodePartage.Cle(code, Protocole.DeHex(x.Sel)); selCle = x.Sel; }
                            cleCode = cle;
                        }
                        string annonce = Protocole.DeB64(a[5]);
                        if (!string.IsNullOrEmpty(annonce)) NomAnnonce = annonce;
                        x.Nc = Protocole.Alea();
                        x.Cle = Protocole.CleSession(cleCode, x.Sel, x.Ns, x.Nc, eph.Publique, a[4], secret);
                    }
                    x.L.EcrireLigne(verbe + " " + arg + " " + pos + " " + x.Nc + " " + Protocole.MacDemande(x.Cle, x.Sel, x.Ns, x.Nc, verbe, arg, pos));
                    while (true)
                    {
                        string r = x.L.LireLigne();
                        if (r == null) throw new IOException(Hote + " a fermé la connexion sans répondre");
                        string[] p = r.Split(' ');
                        if (p[0] == "PATIENCE")
                        {
                            Suivi s = Suivi;
                            if (s != null && p.Length > 1) s.Detail = Hote + " : " + (Protocole.DeB64(p[1]) ?? "");
                            continue;
                        }
                        if (p[0] == "ERR") throw Refus(p);
                        long longueur;
                        if (p.Length != 3 || p[0] != "OK" || !long.TryParse(p[1], NumberStyles.None, CultureInfo.InvariantCulture, out longueur) || !Protocole.Hex(p[2], 64))
                            throw new IOException("réponse illisible de " + Hote);
                        x.Longueur = longueur;
                        x.MacServeur = p[2];
                        x.CleChiffre = Protocole.CleChiffre(x.Cle, x.Ns, x.Nc);
                        x.L.Delai = 60000;
                        return x;
                    }
                }
                catch (SocketException e) { throw new IOException("liaison avec " + Hote + " impossible : " + e.Message, e); }
                catch (ObjectDisposedException e) { throw new IOException("liaison avec " + Hote + " fermée", e); }
                catch (CryptographicException e) { throw new IOException("chiffrement impossible : " + e.Message, e); }
            }
            catch
            {
                x.Dispose();
                throw;
            }
        }

        IOException Refus(string[] p)
        {
            string code = p.Length > 1 ? p[1] : "";
            string texte = p.Length > 2 ? Protocole.DeB64(p[2]) ?? "" : "";
            DernierRefus = code;
            switch (code)
            {
                case "CODE": return new IOException("code refusé par " + Hote + " (le code affiché sur ce PC a peut-être changé : choisis à nouveau ce PC et tape son code)");
                case "INCONNU": return new IOException("ce fichier n'est pas dans la liste que partage " + Hote);
                case "CHANGE": return new IOException("ce fichier a changé sur " + Hote + " depuis la liste : relance « Rechercher les mises à jour »");
                case "JEU": return new IOException("le jeu tourne sur " + Hote + " : rien n'est envoyé pendant une partie ; la copie reprendra où elle en était");
                case "MAISON": return new IOException(Hote + " n'envoie le jeu que par le réseau de la maison ou par Radmin VPN (jamais par un autre VPN ni Internet)");
                case "OCCUPE": return new IOException(Hote + " sert déjà d'autres PC : réessaie dans un moment");
                case "AUCUNE": return new IOException(Hote + " " + DepotPartage.PasDePublication);
                case "VERSION": return new IOException(Hote + " a un launcher d'une autre version : mets les deux launchers à jour");
                default: return new IOException(Hote + " a refusé la demande" + (texte.Length > 0 ? " : " + texte : ""));
            }
        }

        // Le PC par son nom, puis à sa dernière adresse connue ; s'il ne répond plus (adresse
        // changée, nom inconnu du réseau), on demande aux PC qui partagent qui il est.
        TcpClient Connecter()
        {
            // (1.5.3, décision I : la seule porte vers un autre PC ; fermée, rien ne part, pas même une recherche du nom.)
            if (!EntrePc.Permis) throw new IOException(EntrePc.Phrase);
            var essais = new List<IPEndPoint>();
            IPEndPoint d;
            lock (verrou) d = derniere;
            if (d != null) essais.Add(d);
            foreach (IPAddress a in Resoudre(Hote)) Ajouter(essais, new IPEndPoint(a, Port));
            IPAddress connue;
            if (IPAddress.TryParse(ipConnue, out connue)) Ajouter(essais, new IPEndPoint(connue, Port));
            string pourquoi = null;
            foreach (IPEndPoint p in essais)
            {
                TcpClient c = Essayer(p, ref pourquoi);
                if (c != null) { lock (verrou) derniere = p; return c; }
            }
            foreach (PcPartage pc in Decouverte.Chercher(Port, 1200))
            {
                if (!string.Equals(pc.Nom, Hote, StringComparison.OrdinalIgnoreCase) && pc.Ip != Hote) continue;
                var p = new IPEndPoint(IPAddress.Parse(pc.Ip), pc.Port);
                TcpClient c = Essayer(p, ref pourquoi);
                if (c != null) { lock (verrou) derniere = p; return c; }
            }
            throw new IOException(Hote + " ne répond pas (son launcher est fermé, son partage arrêté, ce PC est éteint, ou il est sur un autre réseau ; par Radmin VPN : les deux PC doivent être connectés au même réseau Radmin)" + (pourquoi != null ? " [" + pourquoi + "]" : ""));
        }

        static void Ajouter(List<IPEndPoint> l, IPEndPoint p)
        {
            if (!l.Any(x => x.Address.Equals(p.Address) && x.Port == p.Port)) l.Add(p);
        }

        static IPAddress[] Resoudre(string hote)
        {
            IPAddress ip;
            if (IPAddress.TryParse(hote, out ip)) return new[] { ip };
            try
            {
                IAsyncResult r = Dns.BeginGetHostAddresses(hote, null, null);
                if (!r.AsyncWaitHandle.WaitOne(4000)) return new IPAddress[0];
                IPAddress[] l = Dns.EndGetHostAddresses(r);
                return l.Where(a => a.AddressFamily == AddressFamily.InterNetwork).Concat(l.Where(a => a.AddressFamily == AddressFamily.InterNetworkV6)).ToArray();
            }
            catch { return new IPAddress[0]; }
        }

        static TcpClient Essayer(IPEndPoint p, ref string pourquoi)
        {
            if (!EntrePc.Permis) { pourquoi = EntrePc.Phrase; return null; }
            if (Reseaux.Joignable(p.Address) == null) { pourquoi = p.Address + " n'est une adresse ni du réseau de la maison ni de Radmin VPN"; return null; }
            var c = new TcpClient(p.AddressFamily);
            try
            {
                IAsyncResult r = c.BeginConnect(p.Address, p.Port, null, null);
                if (!r.AsyncWaitHandle.WaitOne(DelaiConnexion)) { c.Close(); pourquoi = p.Address + " : pas de réponse"; return null; }
                c.EndConnect(r);
                return c;
            }
            catch (Exception e)
            {
                try { c.Close(); } catch { }
                pourquoi = p.Address + " : " + e.Message;
                return null;
            }
        }
    }

    // Le contenu d'un fichier qui arrive du PC qui partage, déchiffré au fil de la lecture.
    sealed class FluxReseau : Stream
    {
        readonly EchangeReseau x;
        readonly Ctr ctr;
        readonly string qui;
        long reste;

        public FluxReseau(EchangeReseau x, string qui)
        {
            this.x = x;
            this.qui = qui;
            reste = x.Longueur;
            ctr = new Ctr(x.CleChiffre);
        }

        public override int Read(byte[] t, int o, int n)
        {
            if (reste <= 0 || n <= 0) return 0;
            int k;
            try { k = x.L.Lire(t, o, (int)Math.Min(n, reste)); }
            catch (ObjectDisposedException) { throw new IOException("la liaison avec " + qui + " est fermée"); }
            catch (IOException e) { throw new IOException("la liaison avec " + qui + " s'est coupée : " + e.Message, e); }
            if (k <= 0) throw new IOException("la liaison avec " + qui + " s'est coupée (il manquait " + Texte.Taille(reste) + ")");
            ctr.Appliquer(t, o, k);
            reste -= k;
            return k;
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing) { x.Dispose(); ctr.Dispose(); }
            base.Dispose(disposing);
        }

        public override bool CanRead { get { return true; } }
        public override bool CanSeek { get { return false; } }
        public override bool CanWrite { get { return false; } }
        public override long Length { get { throw new NotSupportedException(); } }
        public override long Position { get { throw new NotSupportedException(); } set { throw new NotSupportedException(); } }
        public override void Flush() { }
        public override long Seek(long offset, SeekOrigin origin) { throw new NotSupportedException(); }
        public override void SetLength(long value) { throw new NotSupportedException(); }
        public override void Write(byte[] buffer, int offset, int count) { throw new NotSupportedException(); }
    }

    // ---------- Côté du PC qui partage ----------

    // Ce que le partage propose : la liste (un manifeste, comme celui d'une source préparée) et,
    // pour chaque fichier de la liste, où le lire sur ce PC.
    sealed class OffrePartage
    {
        public Manifeste M;
        public string Texte = "";
        public string TexteSansJeu = "";      // la liste pour un PC qui n'est pas de la maison (par un VPN)
        public DateTime Quand;
        public readonly Dictionary<string, OrigineFichier> Fichiers = new Dictionary<string, OrigineFichier>(StringComparer.OrdinalIgnoreCase);
    }

    sealed class OrigineFichier
    {
        public string Chemin;        // le fichier sur ce PC, ou null si Contenu
        public byte[] Contenu;       // un fichier fourni par le launcher lui-même
        public long Taille;
        public DateTime ModifieUtc;
    }

    sealed class ServeurPartage : IDisposable
    {
        public const int ConnexionsMax = 8;
        public readonly string Racine;
        public readonly string Code;
        public readonly string NomPc = Environment.MachineName;
        readonly string selHex;
        readonly byte[] cle;
        readonly IPAddress ecoute;
        readonly int portVoulu;
        readonly CancellationTokenSource arretServeur = new CancellationTokenSource();
        TcpListener auditeur;
        UdpClient udp;
        volatile bool arrete;
        int actives;
        readonly object verrouOffre = new object();
        volatile OffrePartage offre;
        CacheEmpreintes cache;
        sealed class Empreinte { public long Taille, Date; public string Sha; }
        readonly Dictionary<string, Empreinte> horsInstallation = new Dictionary<string, Empreinte>(StringComparer.OrdinalIgnoreCase);
        sealed class Echecs { public int Nombre; public DateTime Jusqua; }
        readonly Dictionary<string, Echecs> echecs = new Dictionary<string, Echecs>();
        readonly HashSet<TcpClient> ouvertes = new HashSet<TcpClient>();
        readonly Dictionary<TcpClient, string> parDe = new Dictionary<TcpClient, string>();   // (sous le verrou d'« ouvertes »)
        readonly HashSet<string> refusesNotes = new HashSet<string>();
        readonly Dictionary<int, string> envois = new Dictionary<int, string>();
        long octetsEnvoyes;
        int fichiersEnvoyes, codesRefuses, numero;
        volatile string dernierPc = "";
        // (Essai : le serveur ne contrôle plus la signature des demandes, pour vérifier que le
        // client, lui, refuse une réponse signée avec un autre code.)
        public bool AccepterToutEssai;
        // (Essai : par où arrivent les connexions et les questions, au lieu de la carte réseau.)
        public Func<IPAddress, string> ParEssai;
        // Les VPN par lesquels ce PC accepte de partager (« Radmin VPN »), changeables en marche.
        volatile string[] vpns = new string[0];
        // Les codes faux venus d'un VPN : à EchecsVpnMax en 24 heures (fenêtre glissante), plus rien
        // n'est servi par un VPN jusqu'à ce que le plus ancien d'entre eux ait 24 heures, ou
        // jusqu'au prochain partage (la maison n'est pas touchée).
        public const int EchecsVpnMax = 20;
        readonly List<DateTime> echecsVpn = new List<DateTime>();

        public int Port { get; private set; }
        public int PortUdp { get; private set; }
        public bool EnMarche { get { return auditeur != null && !arrete; } }
        public OffrePartage Offre { get { return offre; } }
        public bool EnvoieQuelqueChose { get { lock (envois) return envois.Count > 0; } }
        public int FichiersEnvoyes { get { return fichiersEnvoyes; } }
        public int CodesRefuses { get { return codesRefuses; } }
        public string[] Vpns
        {
            get { return vpns; }
            set
            {
                string[] permis = (value ?? new string[0]).Where(v => Reseaux.Possibles.Contains(v)).Distinct().ToArray();
                vpns = permis;
                // (Un VPN retiré : ses connexions en cours sont coupées tout de suite.)
                lock (ouvertes)
                    foreach (KeyValuePair<TcpClient, string> kv in parDe)
                        if (kv.Value.Length > 0 && !permis.Contains(kv.Value)) { try { kv.Key.Close(); } catch { } }
            }
        }

        // Le moment où le partage par VPN reprend (trop de codes faux) ; null : il n'est pas suspendu.
        public DateTime? VpnSuspenduJusqua
        {
            get
            {
                lock (echecsVpn)
                {
                    DateTime limite = DateTime.UtcNow.AddHours(-24);
                    echecsVpn.RemoveAll(t => t < limite);
                    if (echecsVpn.Count < EchecsVpnMax) return null;
                    return echecsVpn[echecsVpn.Count - EchecsVpnMax].AddHours(24);
                }
            }
        }

        // « ecoute » : IPAddress.IPv6Any (toutes les adresses, IPv4 comprise) ; la boucle locale
        // pendant un essai. « port » 0 : un port libre (essais).
        public ServeurPartage(string racine, string code, byte[] sel, IPAddress ecoute = null, int port = AdresseReseau.PortParDefaut)
        {
            Racine = Chemins.Propre(racine);
            Code = CodePartage.Normaliser(code);
            if (Code == null) throw new ArgumentException("code de partage invalide");
            if (sel == null || sel.Length < 16) throw new ArgumentException("sel du code invalide");
            selHex = Texte.Hex(sel);
            cle = CodePartage.Cle(Code, sel);
            this.ecoute = ecoute ?? IPAddress.IPv6Any;
            portVoulu = port;
        }

        // ---------- La liste ----------

        bool DansInstallation(string chemin) { return chemin != null && chemin.StartsWith(Racine + "\\", StringComparison.OrdinalIgnoreCase); }

        string Connue(Installation.Entree e)
        {
            if (DansInstallation(e.Origine)) return cache.Chercher(e.Rel.ToLowerInvariant(), e.Taille, e.ModifieUtc);
            lock (horsInstallation)
            {
                Empreinte x;
                if (horsInstallation.TryGetValue(e.Origine, out x) && x.Taille == e.Taille && x.Date == e.ModifieUtc.Ticks) return x.Sha;
            }
            return null;
        }

        void Noter(Installation.Entree e)
        {
            if (DansInstallation(e.Origine)) cache.Noter(e.Rel.ToLowerInvariant(), e.Taille, e.ModifieUtc, e.Sha);
            else lock (horsInstallation) horsInstallation[e.Origine] = new Empreinte { Taille = e.Taille, Date = e.ModifieUtc.Ticks, Sha = e.Sha };
        }

        // Fait (ou refait) la liste : les fichiers que « Préparer une source » prendrait, avec leur
        // empreinte. Une empreinte déjà calculée pour la même taille et la même date est reprise
        // (le premier partage lit tout ; les suivants, seulement ce qui a changé).
        public OffrePartage Construire(Suivi suivi, CancellationToken arret)
        {
            lock (verrouOffre)
            {
                var sw = Stopwatch.StartNew();
                // (Relu à chaque fois : la fenêtre du launcher peut avoir noté des empreintes entre-temps.)
                cache = CacheEmpreintes.Charger(Racine);
                if (suivi != null) suivi.Commencer("Liste des fichiers à partager", 0, 0);
                if (!Installation.EstUneInstallation(Racine)) throw new InvalidOperationException("« " + Racine + " » n'est pas une installation de HNH build");
                // (1.5.0, revue 37 point 3.4) Une liste positive : le jeu seulement (jeu\**, lu, jamais modifié). Le
                // launcher, HNH build et les prérequis partent par la publication signée (PUBLICATION, CONTENU), qui ne
                // donne que ce que son manifeste nomme. L'atelier, gh, references-copie, journal, tools, les sauvegardes
                // et les données personnelles ne partent jamais.
                List<Installation.Entree> entrees = ListeDuJeu(Racine, arret);
                DateTime dateLanceur = File.GetLastWriteTimeUtc(Chemins.Exe);
                var aLire = new List<Installation.Entree>();
                foreach (Installation.Entree e in entrees)
                {
                    if (e.Contenu != null) { e.Sha = Hachage.Octets(e.Contenu); e.ModifieUtc = dateLanceur; continue; }
                    e.Sha = Connue(e);
                    if (e.Sha == null) aLire.Add(e);
                }
                if (aLire.Count > 0)
                {
                    long octets = aLire.Sum(x => x.Taille);
                    Journal.Info("Partage : " + aLire.Count + " fichier(s) à lire pour leur empreinte (" + Texte.Taille(octets) + ")");
                    if (suivi != null) suivi.Commencer("Empreintes des fichiers à partager (une seule fois : elles sont gardées)", octets, aLire.Count);
                    try
                    {
                        Hachage.Plusieurs(aLire, x => x.Origine, Installation.LecturesEnsemble(Racine), (x, sha, faute) =>
                        {
                            if (faute != null) { Journal.Erreur("Partage : " + x.Rel + " illisible, laissé hors de la liste", faute); return; }
                            try
                            {
                                var i = new FileInfo(x.Origine);
                                if (i.Length != x.Taille || i.LastWriteTimeUtc != x.ModifieUtc) { Journal.Alerte("Partage : " + x.Rel + " a changé pendant sa lecture, laissé hors de la liste pour cette fois"); return; }
                            }
                            catch { return; }
                            x.Sha = sha;
                            Noter(x);
                        }, suivi, arret);
                    }
                    // (Même arrêtée, ce qui est lu est gardé : la fois suivante reprend là.)
                    finally { cache.Enregistrer(); }
                }

                var o = new OffrePartage();
                var m = new Manifeste();
                m.Date = DateTime.UtcNow.ToString("yyyy-MM-ddTHH:mm:ssZ", CultureInfo.InvariantCulture);
                m.GenerePar = Appli.Nom + " " + Appli.VersionTexte + " (partage de " + NomPc + ")";
                m.VersionOutil = Installation.VersionOutil(Racine);
                long tailleJeu = 0;
                int nombreJeu = 0, laisses = 0;
                foreach (Installation.Entree e in entrees)
                {
                    if (e.Sha == null) { laisses++; continue; }
                    var f = new FichierManifeste { Chemin = e.Rel, Taille = e.Taille, Sha256 = e.Sha, ModifieUtc = e.ModifieUtc, Racine = Manifeste.RacineInstallation, Partie = e.Partie };
                    m.Fichiers.Add(f);
                    o.Fichiers[f.CheminDansSource] = new OrigineFichier { Chemin = e.Contenu == null ? e.Origine : null, Contenu = e.Contenu, Taille = e.Taille, ModifieUtc = e.ModifieUtc };
                    if (e.Partie == "jeu") { tailleJeu += e.Taille; nombreJeu++; }
                }
                m.VersionJeu = nombreJeu + " fichiers, " + Texte.Taille(tailleJeu);
                // (Plus de launcher dans la liste depuis 1.5.0 : il vient de la publication signée.)
                o.Texte = m.Ecrire();
                o.M = Manifeste.Lire(o.Texte);    // (relue : jamais une liste que le launcher refuserait)
                o.TexteSansJeu = Manifeste.SansLeJeu(o.Texte);
                o.Quand = DateTime.Now;
                offre = o;
                Journal.Info("Partage : liste prête en " + sw.Elapsed.TotalSeconds.ToString("0.0", Texte.Fr) + " s : " + m.Fichiers.Count + " fichiers (" + Texte.Taille(m.TailleTotale) + "), outil " + m.VersionOutil + ", launcher " + m.LauncherVersion
                    + (laisses > 0 ? " ; " + laisses + " fichier(s) laissé(s) hors de la liste" : "") + " ; le jeu (" + nombreJeu + " fichiers) par la maison et Radmin VPN seulement");
                return o;
            }
        }

        // Les fichiers du jeu de cette installation (jeu\**), et rien d'autre : seul ce dossier est parcouru.
        // (1.5.1, revue A, m3) Une jonction, un lien symbolique (dossier ou fichier) ou tout autre point d'analyse
        // rencontré sous jeu\ n'est ni suivi ni partagé : il pourrait mener hors du jeu, ou tourner en rond. Il est
        // sauté, et le journal le dit ; « ignores » reçoit son chemin (les essais). Le dossier jeu\ lui-même est la
        // racine choisie : s'il est une jonction (le jeu rangé sur un autre disque), il est suivi, et le journal le dit.
        internal static List<Installation.Entree> ListeDuJeu(string racine, CancellationToken arret, List<string> ignores = null)
        {
            var l = new List<Installation.Entree>();
            string jeu = Path.Combine(racine, "jeu");
            if (!Directory.Exists(jeu)) return l;
            try { if ((File.GetAttributes(jeu) & FileAttributes.ReparsePoint) != 0) Journal.Info("Partage : « " + jeu + " » est une jonction ou un lien : c'est le dossier du jeu choisi, il est suivi (rien n'est suivi en dessous)."); }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { Journal.Erreur("Partage : dossier illisible : " + jeu, e); return l; }
            Action<string, string> ignorer = (chemin, quoi) =>
            {
                string rel = chemin.Substring(racine.Length).TrimStart('\\').Replace('\\', '/');
                if (ignores != null) ignores.Add(rel);
                Journal.Alerte("Partage : " + quoi + " ignoré (ni suivi ni partagé) : " + rel);
            };
            var pile = new Stack<string>();
            pile.Push(jeu);
            while (pile.Count > 0)
            {
                arret.ThrowIfCancellationRequested();
                string courant = pile.Pop();
                string[] fichiers, dossiers;
                try { fichiers = Directory.GetFiles(courant); dossiers = Directory.GetDirectories(courant); }
                catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { Journal.Erreur("Partage : dossier illisible : " + courant, e); continue; }
                foreach (string f in fichiers)
                {
                    string rel = f.Substring(racine.Length).TrimStart('\\').Replace('\\', '/');
                    if (ParPc.Est(rel) || Manifeste.CheminSur(rel) == null) continue;
                    var i = new FileInfo(f);
                    if ((i.Attributes & FileAttributes.ReparsePoint) != 0) { ignorer(f, "lien vers un fichier"); continue; }
                    l.Add(new Installation.Entree { Rel = rel, Origine = i.FullName, Taille = i.Length, ModifieUtc = i.LastWriteTimeUtc });
                }
                foreach (string s in dossiers)
                {
                    FileAttributes a;
                    try { a = File.GetAttributes(s); }
                    catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { Journal.Erreur("Partage : dossier illisible : " + s, e); continue; }
                    if ((a & FileAttributes.ReparsePoint) != 0) { ignorer(s + "\\", "jonction ou lien vers un dossier"); continue; }
                    pile.Push(s);
                }
            }
            return l;
        }

        // ---------- Écoute ----------

        public void Demarrer()
        {
            // (1.5.3, décision I : ce PC ne donne plus rien ; aucun port en écoute ; EntrePc.)
            if (!EntrePc.Permis) throw new InvalidOperationException("le partage n'existe plus dans ce launcher (1.5.3)");
            if (offre == null) throw new InvalidOperationException("la liste des fichiers n'est pas prête");
            TcpListener t;
            try
            {
                t = new TcpListener(ecoute, portVoulu);
                if (ecoute.Equals(IPAddress.IPv6Any)) t.Server.DualMode = true;
                t.Start(16);
            }
            catch (SocketException e) when (ecoute.Equals(IPAddress.IPv6Any) && e.SocketErrorCode == SocketError.AddressFamilyNotSupported)
            {
                // (IPv6 coupé sur ce PC : IPv4 seulement.)
                t = new TcpListener(IPAddress.Any, portVoulu);
                t.Start(16);
            }
            catch (SocketException e) when (e.SocketErrorCode == SocketError.AddressAlreadyInUse)
            {
                throw new InvalidOperationException("le port " + portVoulu + " est déjà pris sur ce PC (un autre launcher qui partage déjà ?)", e);
            }
            auditeur = t;
            Port = ((IPEndPoint)t.LocalEndpoint).Port;
            try
            {
                bool boucle = IPAddress.IsLoopback(ecoute);
                udp = new UdpClient(new IPEndPoint(boucle ? IPAddress.Loopback : IPAddress.Any, boucle ? 0 : Port));
                PortUdp = ((IPEndPoint)udp.Client.LocalEndPoint).Port;
                new Thread(Repondre) { IsBackground = true, Name = "partage-decouverte" }.Start();
            }
            catch (Exception e)
            {
                Journal.Erreur("Partage : la réponse aux recherches (UDP " + Port + ") ne démarre pas ; les autres PC devront taper le nom de ce PC", e);
                udp = null;
            }
            new Thread(Accueillir) { IsBackground = true, Name = "partage-accueil" }.Start();
            string[] v = vpns;
            Journal.Info("Partage en marche : " + NomPc + " (" + string.Join(", ", Protocole.AdressesIci()) + "), port " + Port
                + (v.Length > 0 ? " ; aussi par " + string.Join(", ", v.Select(x => x + " (" + string.Join(", ", Reseaux.AdressesVpn(x)) + ")")) : " ; réseau de la maison seulement") + ".");
        }

        public void Arreter()
        {
            if (arrete) return;
            arrete = true;
            try { arretServeur.Cancel(); } catch { }
            try { if (auditeur != null) auditeur.Stop(); } catch { }
            try { if (udp != null) udp.Close(); } catch { }
            lock (ouvertes)
            {
                foreach (TcpClient c in ouvertes) { try { c.Close(); } catch { } }
                ouvertes.Clear();
            }
            if (auditeur != null) Journal.Info("Partage arrêté.");
        }

        public void Dispose() { Arreter(); }

        // (Essais : oublie les codes faux de chaque adresse, pour la suite ; ceux venus d'un VPN
        // restent comptés, sauf « vpn » vrai.)
        public void OublierEchecs(bool vpn = false)
        {
            lock (echecs) echecs.Clear();
            if (vpn) lock (echecsVpn) echecsVpn.Clear();
        }

        // Le jeu, pour cette connexion ? (Essais : ce que dit ParEssai suffit.)
        bool JeuPermis(TcpClient c, IPAddress distant)
        {
            if (ParEssai != null) return true;
            IPAddress locale = null;
            try { var p = c.Client.LocalEndPoint as IPEndPoint; if (p != null) locale = p.Address; } catch { }
            return Reseaux.JeuPermis(distant, locale);
        }

        // Par où arrive une connexion : « » la maison, le nom du VPN, null refusée.
        string Par(TcpClient c, IPAddress distant)
        {
            Func<IPAddress, string> essai = ParEssai;
            if (essai != null) { string e = essai(distant); return e == null || e.Length == 0 || vpns.Contains(e) ? e : null; }
            IPAddress locale = null;
            try { var p = c.Client.LocalEndPoint as IPEndPoint; if (p != null) locale = p.Address; } catch { }
            return Reseaux.Classer(distant, locale, vpns);
        }

        void Repondre()
        {
            const string question = Protocole.Nom + " ?";
            Socket s = udp.Client;
            bool parCarte = true;
            try { s.SetSocketOption(SocketOptionLevel.IP, SocketOptionName.PacketInformation, true); }
            catch { parCarte = false; }
            var tampon = new byte[512];
            while (!arrete)
            {
                EndPoint de = new IPEndPoint(IPAddress.Any, 0);
                SocketFlags f = SocketFlags.None;
                IPPacketInformation info;
                int n;
                try { n = s.ReceiveMessageFrom(tampon, 0, tampon.Length, ref f, ref de, out info); }
                catch { if (arrete) return; Thread.Sleep(20); continue; }
                var ipde = de as IPEndPoint;
                if (ipde == null) continue;
                // Par quelle carte la question est arrivée : la maison, Radmin VPN s'il est permis, sinon rien.
                string par;
                Func<IPAddress, string> essai = ParEssai;
                if (essai != null) { par = essai(ipde.Address); if (par != null && par.Length > 0 && !vpns.Contains(par)) par = null; }
                else par = parCarte ? Reseaux.ClasserParIndex(ipde.Address, info.Interface, vpns) : (Protocole.AdresseAdmise(ipde.Address) ? "" : null);
                if (par == null) continue;
                if (Encoding.ASCII.GetString(tampon, 0, n).Trim() != question) continue;
                if (par.Length > 0 && VpnSuspenduJusqua.HasValue) continue;
                // (Par un VPN, pas de nom : rien sur ce PC sans le code.)
                byte[] r = Encoding.ASCII.GetBytes(Protocole.Entete + " " + Port.ToString(CultureInfo.InvariantCulture) + " " + (par.Length == 0 ? Protocole.B64(NomPc) : "-") + "\n");
                try { udp.Send(r, r.Length, ipde); } catch { }
            }
        }

        void Accueillir()
        {
            while (!arrete)
            {
                TcpClient c;
                try { c = auditeur.AcceptTcpClient(); }
                catch { if (arrete) return; Thread.Sleep(100); continue; }
                if (Interlocked.Increment(ref actives) > ConnexionsMax)
                {
                    Interlocked.Decrement(ref actives);
                    try { using (var l = new Liaison(c)) { l.Delai = 2000; l.EcrireLigne("ERR OCCUPE -"); } } catch { }
                    continue;
                }
                lock (ouvertes) ouvertes.Add(c);
                var fil = new Thread(() =>
                {
                    try { Servir(c); }
                    catch (Exception e) { if (!arrete) Journal.Info("Partage : connexion terminée sur une erreur : " + e.Message); }
                    finally
                    {
                        lock (ouvertes) { ouvertes.Remove(c); parDe.Remove(c); }
                        try { c.Close(); } catch { }
                        Interlocked.Decrement(ref actives);
                    }
                }) { IsBackground = true, Name = "partage-connexion" };
                fil.Start();
            }
        }

        int Attente(IPAddress ip)
        {
            lock (echecs)
            {
                Echecs e;
                if (echecs.TryGetValue(ip.ToString(), out e) && e.Jusqua > DateTime.UtcNow) return (int)Math.Ceiling((e.Jusqua - DateTime.UtcNow).TotalSeconds);
            }
            return 0;
        }

        // Cinq codes faux de suite : une minute de refus, puis le double à chaque nouveau (30 min au
        // plus). Venus d'un VPN, ils comptent aussi pour tout le VPN (EchecsVpnMax en 24 heures).
        void NoterEchec(IPAddress ip, string par)
        {
            lock (echecs)
            {
                Echecs e;
                if (!echecs.TryGetValue(ip.ToString(), out e)) echecs[ip.ToString()] = e = new Echecs();
                e.Nombre++;
                if (e.Nombre >= 5) e.Jusqua = DateTime.UtcNow.AddSeconds(Math.Min(1800, 60 * Math.Pow(2, e.Nombre - 5)));
            }
            if (!string.IsNullOrEmpty(par))
            {
                int nombre;
                lock (echecsVpn)
                {
                    DateTime limite = DateTime.UtcNow.AddHours(-24);
                    echecsVpn.RemoveAll(t => t < limite);
                    echecsVpn.Add(DateTime.UtcNow);
                    nombre = echecsVpn.Count;
                }
                if (nombre == EchecsVpnMax)
                    Journal.Alerte("Partage : " + EchecsVpnMax + " codes faux venus de " + par + " en 24 heures : plus rien n'est servi par " + par
                        + " pendant 24 heures, ou jusqu'à ce que le partage soit relancé (la maison n'est pas touchée)");
            }
        }

        static void Refuser(Liaison l, string code, string texte)
        {
            try { l.EcrireLigne("ERR " + code + " " + Protocole.B64(texte)); } catch { }
        }

        void Servir(TcpClient c)
        {
            using (var l = new Liaison(c))
            {
                IPAddress ip = l.Distant;
                string par = Par(c, ip);
                if (par == null)
                {
                    string i = ip == null ? "?" : ip.ToString();
                    bool nouvelle;
                    lock (refusesNotes) nouvelle = refusesNotes.Add(i);
                    if (nouvelle) Journal.Alerte("Partage : connexion refusée depuis " + i + " (ni le réseau de la maison, ni un VPN permis sur ce PC ; les suivantes de cette adresse ne sont plus notées)");
                    return;
                }
                lock (ouvertes) { if (!ouvertes.Contains(c)) return; parDe[c] = par; }
                if (par.Length > 0 && !vpns.Contains(par)) return;   // (VPN retiré pendant ce temps)
                string qui = ip + (par.Length > 0 ? " (par " + par + ")" : "");
                bool jeu = Reseaux.Possibles.Contains(par) || (par.Length == 0 && JeuPermis(c, ip));   // (règle 22 : le jeu, par la maison ou Radmin VPN)
                l.Delai = 15000;
                string premiere = l.LireLigne();
                if (premiere == null) return;
                if (premiere.StartsWith("GET ", StringComparison.Ordinal) || premiere.StartsWith("HEAD ", StringComparison.Ordinal))
                {
                    // La page et le launcher sans code : pour la maison seulement.
                    if (par.Length > 0) { Journal.Info("Partage : page demandée par " + qui + " : rien sans le code par un VPN"); return; }
                    ServirPage(l, premiere, ip);
                    return;
                }
                string[] q = premiere.Split(' ');
                if (q.Length != 3 || q[0] != Protocole.Nom || q[1] != Protocole.Version.ToString(CultureInfo.InvariantCulture)) { Refuser(l, "VERSION", "protocole inconnu"); return; }
                if (Ephemere.Lire(q[2]) == null) { Refuser(l, "DEMANDE", "clé de connexion illisible"); return; }
                int attente = Attente(ip);
                if (par.Length > 0)
                {
                    DateTime? reprise = VpnSuspenduJusqua;
                    if (reprise.HasValue) attente = Math.Max(attente, (int)Math.Ceiling((reprise.Value - DateTime.UtcNow).TotalSeconds));
                }
                if (attente > 0) { l.EcrireLigne(Protocole.Entete + " REFUS " + attente.ToString(CultureInfo.InvariantCulture)); return; }
                string ns = Protocole.Alea();
                byte[] cleSession;
                string verbe, arg, pos, nc;
                using (var eph = new Ephemere())
                {
                    // (Par un VPN, pas de nom avant le code.)
                    l.EcrireLigne(Protocole.Entete + " " + selHex + " " + ns + " " + eph.Publique + " " + (par.Length == 0 ? Protocole.B64(NomPc) : "-"));
                    string demande = l.LireLigne();
                    if (demande == null) return;
                    string[] p = demande.Split(' ');
                    if (p.Length != 5 || !Protocole.Hex(p[3], 32) || !Protocole.Hex(p[4], 64)) { Refuser(l, "DEMANDE", "demande illisible"); return; }
                    verbe = p[0]; arg = p[1]; pos = p[2]; nc = p[3];
                    byte[] secret = eph.Secret(q[2]);
                    if (secret == null) { Refuser(l, "DEMANDE", "clé de connexion illisible"); return; }
                    cleSession = Protocole.CleSession(cle, selHex, ns, nc, q[2], eph.Publique, secret);
                    if (!AccepterToutEssai && !Protocole.Egaux(Protocole.MacDemande(cleSession, selHex, ns, nc, verbe, arg, pos), p[4]))
                    {
                        NoterEchec(ip, par);
                        Interlocked.Increment(ref codesRefuses);
                        Journal.Alerte("Partage : demande refusée depuis " + qui + " (code faux)");
                        Refuser(l, "CODE", "code refusé");
                        return;
                    }
                }
                lock (echecs) echecs.Remove(ip.ToString());
                dernierPc = qui;
                l.Delai = 60000;
                byte[] cleChiffre = Protocole.CleChiffre(cleSession, ns, nc);
                switch (verbe)
                {
                    case "BONJOUR":
                        {
                            OffrePartage o = offre;
                            var vus = o == null ? new List<FichierManifeste>() : o.M.Fichiers.Where(f => jeu || f.Partie != "jeu").ToList();
                            var j = new JsonObjet().Avec("nom", NomPc).Avec("launcher", Appli.VersionTexte).Avec("outil", o != null ? o.M.VersionOutil : "")
                                .Avec("jeu", Programmes.JeuEnCours()).Avec("fichiers", (long)vus.Count).Avec("taille", vus.Sum(f => f.Taille));
                            EnvoyerCorps(l, cleSession, cleChiffre, ns, nc, verbe, arg, pos, Encoding.UTF8.GetBytes(Json.Ecrire(j, false)));
                            break;
                        }
                    case "MANIFESTE":
                        {
                            // Pendant une partie : la dernière liste, sans rien relire sur le disque.
                            OffrePartage o = Programmes.JeuEnCours() ? offre : OffreAJour(l);
                            if (o == null) { Refuser(l, "JEU", "partie en cours"); return; }
                            EnvoyerCorps(l, cleSession, cleChiffre, ns, nc, verbe, arg, pos, Encoding.UTF8.GetBytes(jeu ? o.Texte : o.TexteSansJeu));
                            Journal.Info("Partage : liste envoyée à " + qui + " (" + o.M.Fichiers.Count(f => jeu || f.Partie != "jeu") + " fichiers" + (jeu ? "" : ", sans le jeu : ni la maison ni Radmin VPN") + ")");
                            break;
                        }
                    case "FICHIER":
                        if (!jeu && Manifeste.EstDuJeu(Protocole.DeB64(arg)))
                        {
                            Journal.Alerte("Partage : " + qui + " a demandé un fichier du jeu : refusé (le jeu ne passe que par la maison ou Radmin VPN)");
                            Refuser(l, "MAISON", "le jeu ne passe que par le réseau de la maison ou Radmin VPN");
                            return;
                        }
                        EnvoyerFichier(l, qui, cleSession, cleChiffre, ns, nc, verbe, arg, pos);
                        break;
                    case "PUBLICATION":
                        {
                            // (1.5.0) La dernière publication signée gardée sur ce PC : les autres PC prennent HNH build ici
                            // plutôt que sur GitHub, et contrôlent sa signature eux-mêmes.
                            PublicationDistante pub;
                            try { pub = new DepotDossier(DossierPublications).Derniere(arretServeur.Token); }
                            catch (Exception e) when (e is DepotInjoignable || e is IOException || e is UnauthorizedAccessException || e is InvalidDataException) { pub = null; }
                            if (pub == null || pub.Manifeste == null) { Refuser(l, "AUCUNE", "pas de publication de HNH build sur ce PC"); return; }
                            var j = new JsonObjet().Avec("nom", pub.Nom).Avec("manifeste", Convert.ToBase64String(pub.Manifeste)).Avec("signature", pub.Signature != null ? Convert.ToBase64String(pub.Signature) : "");
                            EnvoyerCorps(l, cleSession, cleChiffre, ns, nc, verbe, arg, pos, Encoding.UTF8.GetBytes(Json.Ecrire(j, false)));
                            Journal.Info("Partage : publication " + pub.Nom + " annoncée à " + qui);
                            break;
                        }
                    case "CONTENU":
                        EnvoyerContenu(l, qui, cleSession, cleChiffre, ns, nc, verbe, arg, pos);
                        break;
                    default:
                        Refuser(l, "DEMANDE", "demande inconnue");
                        break;
                }
            }
        }

        // La liste refaite (rien n'est relu de ce qui n'a pas changé) ; pendant qu'elle se fait,
        // une ligne « PATIENCE » toutes les quatre secondes dit où elle en est.
        OffrePartage OffreAJour(Liaison l)
        {
            var suivi = new Suivi();
            Task<OffrePartage> t = Task.Run(() => Construire(suivi, arretServeur.Token));
            try
            {
                while (!t.Wait(4000))
                {
                    string texte = suivi.Etape + (suivi.OctetsTotal > 0 ? " : " + (suivi.Part * 100).ToString("0", Texte.Fr) + " %" : "");
                    l.EcrireLigne("PATIENCE " + Protocole.B64(texte));
                }
                return t.Result;
            }
            catch (AggregateException e)
            {
                Journal.Erreur("Partage : la liste n'a pas pu être refaite ; la précédente est envoyée", e.InnerException ?? e);
                return offre;
            }
        }

        void EnvoyerCorps(Liaison l, byte[] cleSession, byte[] cleChiffre, string ns, string nc, string verbe, string arg, string pos, byte[] corps)
        {
            string mac = Protocole.MacReponse(cleSession, selHex, ns, nc, verbe, arg, pos, corps.Length, Hachage.Octets(corps));
            l.EcrireLigne("OK " + corps.Length.ToString(CultureInfo.InvariantCulture) + " " + mac);
            var chiffre = (byte[])corps.Clone();
            using (var c = new Ctr(cleChiffre)) c.Appliquer(chiffre, 0, chiffre.Length);
            l.Ecrire(chiffre, 0, chiffre.Length);
        }

        void EnvoyerFichier(Liaison l, string ip, byte[] cleSession, byte[] cleChiffre, string ns, string nc, string verbe, string arg, string pos)
        {
            string chemin = Protocole.DeB64(arg);
            OffrePartage o = offre;
            OrigineFichier f;
            if (chemin == null || o == null || !o.Fichiers.TryGetValue(chemin, out f))
            {
                Journal.Alerte("Partage : " + ip + " a demandé un fichier hors de la liste : « " + (chemin ?? arg) + " » (refusé)");
                Refuser(l, "INCONNU", "pas dans la liste");
                return;
            }
            long position;
            if (!long.TryParse(pos, NumberStyles.None, CultureInfo.InvariantCulture, out position) || position < 0 || position > f.Taille) { Refuser(l, "DEMANDE", "position impossible"); return; }
            if (Programmes.JeuEnCours()) { Refuser(l, "JEU", "partie en cours"); return; }
            Stream source;
            if (f.Contenu != null) source = new MemoryStream(f.Contenu, false);
            else
            {
                var i = new FileInfo(f.Chemin);
                if (!i.Exists || i.Length != f.Taille || i.LastWriteTimeUtc != f.ModifieUtc) { Refuser(l, "CHANGE", "changé depuis la liste"); return; }
                // (Partage en lecture et en suppression : ce PC peut remplacer le fichier pendant l'envoi ; l'envoi continue sur l'ancien.)
                source = new FileStream(f.Chemin, FileMode.Open, FileAccess.Read, FileShare.Read | FileShare.Delete, 4096, FileOptions.SequentialScan);
            }
            int id = Interlocked.Increment(ref numero);
            var sw = Stopwatch.StartNew();
            long longueur = f.Taille - position;
            try
            {
                using (source)
                using (var c = new Ctr(cleChiffre))
                {
                    if (position > 0) source.Seek(position, SeekOrigin.Begin);
                    l.EcrireLigne("OK " + longueur.ToString(CultureInfo.InvariantCulture) + " " + Protocole.MacReponse(cleSession, selHex, ns, nc, verbe, arg, pos, longueur, "-"));
                    lock (envois) envois[id] = chemin.Replace("fichiers\\", "").Replace('\\', '/') + " vers " + ip + " (" + Texte.Taille(f.Taille) + ")";
                    var t = new byte[1024 * 1024];
                    long reste = longueur, depuisControle = 0;
                    while (reste > 0)
                    {
                        if (arrete) throw new IOException("partage arrêté");
                        int n = source.Read(t, 0, (int)Math.Min(t.Length, reste));
                        if (n <= 0) throw new IOException("fichier plus court que dans la liste");
                        c.Appliquer(t, 0, n);
                        l.Ecrire(t, 0, n);
                        reste -= n;
                        Interlocked.Add(ref octetsEnvoyes, n);
                        // (Le jeu vient d'être lancé sur ce PC : l'envoi s'arrête là, l'autre PC reprendra.)
                        depuisControle += n;
                        if (depuisControle >= 64L * 1024 * 1024) { depuisControle = 0; if (Programmes.JeuEnCours()) throw new IOException("le jeu vient d'être lancé sur ce PC"); }
                    }
                }
                Interlocked.Increment(ref fichiersEnvoyes);
                Journal.Info("Partage : " + chemin + " envoyé à " + ip + " (" + Texte.Taille(longueur) + (position > 0 ? " à partir de " + Texte.Taille(position) : "") + " en " + sw.Elapsed.TotalSeconds.ToString("0.0", Texte.Fr) + " s)");
            }
            finally { lock (envois) envois.Remove(id); }
        }

        // Les publications signées gardées sur ce PC (le PC principal : publier.ps1 les y range). maj-hnh est propre
        // au PC : elles ne sont ni dans la liste des fichiers partagés, ni dans une publication.
        public string DossierPublications { get { return Path.Combine(Racine, MajDepot.Dossier, "publications"); } }

        // Un contenu d'une publication gardée : seulement un contenu que son manifeste nomme, jamais pendant une partie.
        void EnvoyerContenu(Liaison l, string ip, byte[] cleSession, byte[] cleChiffre, string ns, string nc, string verbe, string arg, string pos)
        {
            string demande = Protocole.DeB64(arg) ?? "";
            int barre = demande.IndexOf('/');
            string nom = barre > 0 ? demande.Substring(0, barre) : "", sha = barre > 0 ? demande.Substring(barre + 1).ToLowerInvariant() : "";
            long position;
            if (!ManifestePublication.VersionLisible(nom) || !Manifeste.ShaValide(sha) || !long.TryParse(pos, NumberStyles.None, CultureInfo.InvariantCulture, out position)) { Refuser(l, "DEMANDE", "contenu illisible"); return; }
            string dossier = Path.Combine(DossierPublications, nom), fichier = Path.Combine(dossier, sha);
            bool nomme = false;
            try
            {
                var m = ManifestePublication.Lire(Encoding.UTF8.GetString(File.ReadAllBytes(Path.Combine(dossier, ManifestePublication.NomFichier))));
                nomme = m.Fichiers.Any(f => f.Sha256 == sha);
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException || e is FormatException || e is ArgumentException) { }
            var i = new FileInfo(fichier);
            if (!nomme || !i.Exists)
            {
                Journal.Alerte("Partage : " + ip + " a demandé un contenu hors des publications gardées (refusé)");
                Refuser(l, "INCONNU", "pas dans la publication");
                return;
            }
            if (position > i.Length) { Refuser(l, "DEMANDE", "position impossible"); return; }
            if (Programmes.JeuEnCours()) { Refuser(l, "JEU", "partie en cours"); return; }
            long longueur = i.Length - position;
            var sw = Stopwatch.StartNew();
            using (var source = new FileStream(fichier, FileMode.Open, FileAccess.Read, FileShare.Read | FileShare.Delete, 4096, FileOptions.SequentialScan))
            using (var c = new Ctr(cleChiffre))
            {
                if (position > 0) source.Seek(position, SeekOrigin.Begin);
                l.EcrireLigne("OK " + longueur.ToString(CultureInfo.InvariantCulture) + " " + Protocole.MacReponse(cleSession, selHex, ns, nc, verbe, arg, pos, longueur, "-"));
                var t = new byte[1024 * 1024];
                long reste = longueur, depuisControle = 0;
                while (reste > 0)
                {
                    if (arrete) throw new IOException("partage arrêté");
                    int n = source.Read(t, 0, (int)Math.Min(t.Length, reste));
                    if (n <= 0) throw new IOException("contenu plus court que prévu");
                    c.Appliquer(t, 0, n);
                    l.Ecrire(t, 0, n);
                    reste -= n;
                    Interlocked.Add(ref octetsEnvoyes, n);
                    depuisControle += n;
                    if (depuisControle >= 64L * 1024 * 1024) { depuisControle = 0; if (Programmes.JeuEnCours()) throw new IOException("le jeu vient d'être lancé sur ce PC"); }
                }
            }
            Journal.Info("Partage : contenu " + sha.Substring(0, 12) + "… de la publication " + nom + " envoyé à " + ip + " (" + Texte.Taille(longueur) + " en " + sw.Elapsed.TotalSeconds.ToString("0.0", Texte.Inv) + " s)");
        }

        // La page pour le navigateur (sans code) : où prendre le launcher la première fois. Aucun fichier.
        void ServirPage(Liaison l, string premiere, IPAddress ip)
        {
            for (int i = 0; i < 100; i++) { string h = l.LireLigne(); if (h == null || h.Length == 0) break; }
            string[] p = premiere.Split(' ');
            string chemin = p.Length >= 2 ? p[1] : "/";
            bool tete = premiere.StartsWith("HEAD ", StringComparison.Ordinal);
            // (1.5.0 : aucun fichier sans le code, pas même le launcher : il vient du dépôt GitHub hnh-build.)
            if (chemin != "/" && chemin != "/index.html") { Http(l, "404 Not Found", "text/plain; charset=utf-8", "", Encoding.UTF8.GetBytes("introuvable"), -1); return; }
            string nom = WebUtility.HtmlEncode(NomPc);
            var sb = new StringBuilder();
            sb.Append("<!doctype html><html lang=\"fr\"><head><meta charset=\"utf-8\"><title>HNH Launcher : ").Append(nom).Append("</title>");
            sb.Append("<style>body{font-family:'Segoe UI',sans-serif;background:#110a26;color:#f3eefb;max-width:680px;margin:40px auto;padding:0 20px;line-height:1.55}");
            sb.Append("a{color:#ff7ac6;font-weight:600}code{background:#2a1d4d;padding:2px 6px;border-radius:4px;word-break:break-all}li{margin:6px 0}</style></head><body>");
            sb.Append("<h1>HNH Launcher</h1><p>Ce PC, <b>").Append(nom).Append("</b>, partage le jeu avec les autres PC, par le launcher et avec un code.</p>");
            sb.Append("<ol><li>Télécharge <b>HNH Launcher.exe</b> sur le dépôt GitHub <b>hnh-build</b>, page « Releases » (on te donne le lien).</li>");
            sb.Append("<li>Lance-le. Si Windows dit qu'il ne le connaît pas : « Informations complémentaires », puis « Exécuter quand même ».</li>");
            sb.Append("<li>Onglet « Téléchargement » : choisis le dossier, tape le code affiché sur <b>").Append(nom).Append("</b> (son onglet « Téléchargement »), puis « Installer ».</li></ol>");
            sb.Append("<p>Le jeu ne passe que par le launcher, avec le code. Cette page ne donne aucun fichier.</p></body></html>");
            Http(l, "200 OK", "text/html; charset=utf-8", "", Encoding.UTF8.GetBytes(sb.ToString()), -1, tete);
        }

        static void Http(Liaison l, string etat, string type, string enPlus, byte[] corps, long longueur, bool tete = false)
        {
            long n = longueur >= 0 ? longueur : (corps == null ? 0 : corps.Length);
            byte[] t = Encoding.ASCII.GetBytes("HTTP/1.1 " + etat + "\r\nContent-Type: " + type + "\r\nContent-Length: " + n.ToString(CultureInfo.InvariantCulture)
                + "\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n" + enPlus + "\r\n");
            l.Ecrire(t, 0, t.Length);
            if (corps != null && !tete) l.Ecrire(corps, 0, corps.Length);
        }

        // Ce que la fenêtre montre sous le code.
        public string EtatTexte()
        {
            var d = new List<string>();
            lock (envois) if (envois.Count > 0) d.Add("En train d'envoyer : " + string.Join(" ; ", envois.Values) + ".");
            int n = fichiersEnvoyes;
            long o = Interlocked.Read(ref octetsEnvoyes);
            if (n > 0 || o > 0) d.Add(Texte.Pluriel(n, "fichier envoyé", "fichiers envoyés") + " (" + Texte.Taille(o) + ") depuis le début du partage" + (dernierPc.Length > 0 ? ", dernier PC servi : " + dernierPc : "") + ".");
            else d.Add(dernierPc.Length > 0 ? "Dernier PC venu voir : " + dernierPc + " ; rien à envoyer pour l'instant." : "Aucun PC n'est encore venu.");
            if (codesRefuses > 0) d.Add(Texte.Pluriel(codesRefuses, "demande refusée", "demandes refusées") + " (code faux).");
            DateTime? reprise = VpnSuspenduJusqua;
            if (reprise.HasValue && vpns.Length > 0)
            {
                DateTime r = reprise.Value.ToLocalTime();
                d.Add("Trop de codes faux venus de " + string.Join(", ", vpns) + " : plus rien n'est servi par là jusqu'à " + (r.Date == DateTime.Today ? r.ToString("HH:mm", Texte.Fr) : "demain " + r.ToString("HH:mm", Texte.Fr))
                    + " (ou arrête et relance le partage). La maison n'est pas touchée.");
            }
            return string.Join(" ", d);
        }
    }
}
