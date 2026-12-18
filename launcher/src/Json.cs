// HNH Launcher : un petit lecteur et écrivain JSON, sans dépendance.
// Valeurs : JsonObjet, List<object>, string, long, double, bool, null.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.Text;

namespace Hnh
{
    // Un objet JSON qui garde l'ordre de ses clés.
    sealed class JsonObjet : IEnumerable<KeyValuePair<string, object>>
    {
        readonly List<KeyValuePair<string, object>> membres = new List<KeyValuePair<string, object>>();
        readonly Dictionary<string, int> rang = new Dictionary<string, int>(StringComparer.Ordinal);

        public int Count { get { return membres.Count; } }

        public bool Contient(string cle) { return rang.ContainsKey(cle); }

        public object this[string cle]
        {
            get
            {
                int i;
                return rang.TryGetValue(cle, out i) ? membres[i].Value : null;
            }
            set
            {
                int i;
                if (rang.TryGetValue(cle, out i)) membres[i] = new KeyValuePair<string, object>(cle, value);
                else { rang[cle] = membres.Count; membres.Add(new KeyValuePair<string, object>(cle, value)); }
            }
        }

        public JsonObjet Avec(string cle, object valeur) { this[cle] = valeur; return this; }

        public IEnumerator<KeyValuePair<string, object>> GetEnumerator() { return membres.GetEnumerator(); }
        IEnumerator IEnumerable.GetEnumerator() { return membres.GetEnumerator(); }
    }

    // Où se trouve, dans le texte, un membre de l'objet racine (pour le modifier sans toucher au reste).
    sealed class JsonMembre
    {
        public string Cle;
        public int DebutCle;      // le guillemet ouvrant de la clé
        public int DebutValeur;
        public int FinValeur;     // juste après la valeur
    }

    static class Json
    {
        sealed class Lecteur
        {
            readonly string t;
            int p;
            public List<JsonMembre> MembresRacine;
            int profondeur;

            public Lecteur(string texte) { t = texte; p = 0; }

            Exception Faute(string quoi) { return new FormatException("JSON : " + quoi + " (position " + p + ")"); }

            void Blancs()
            {
                while (p < t.Length)
                {
                    char c = t[p];
                    if (c == ' ' || c == '\t' || c == '\r' || c == '\n' || c == (char)0xFEFF) p++;
                    else break;
                }
            }

            public object Tout()
            {
                Blancs();
                object v = Valeur();
                Blancs();
                if (p != t.Length) throw Faute("texte en trop après la valeur");
                return v;
            }

            object Valeur()
            {
                Blancs();
                if (p >= t.Length) throw Faute("fin inattendue");
                char c = t[p];
                if (c == '{') return Objet();
                if (c == '[') return Tableau();
                if (c == '"') return Chaine();
                if (c == 't' && Mot("true")) return true;
                if (c == 'f' && Mot("false")) return false;
                if (c == 'n' && Mot("null")) return null;
                if (c == '-' || (c >= '0' && c <= '9')) return Nombre();
                throw Faute("caractère inattendu « " + c + " »");
            }

            bool Mot(string m)
            {
                if (string.CompareOrdinal(t, p, m, 0, m.Length) != 0) return false;
                p += m.Length;
                return true;
            }

            object Nombre()
            {
                int d = p;
                if (t[p] == '-') p++;
                while (p < t.Length && ((t[p] >= '0' && t[p] <= '9') || t[p] == '.' || t[p] == 'e' || t[p] == 'E' || t[p] == '+' || t[p] == '-')) p++;
                string s = t.Substring(d, p - d);
                long l;
                if (s.IndexOfAny(new[] { '.', 'e', 'E' }) < 0 && long.TryParse(s, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out l)) return l;
                double x;
                if (double.TryParse(s, NumberStyles.Float, CultureInfo.InvariantCulture, out x)) return x;
                throw Faute("nombre illisible « " + s + " »");
            }

            string Chaine()
            {
                p++; // guillemet
                StringBuilder sb = null;
                int d = p;
                while (true)
                {
                    if (p >= t.Length) throw Faute("chaîne non fermée");
                    char c = t[p];
                    if (c == '"')
                    {
                        string fin = t.Substring(d, p - d);
                        p++;
                        return sb == null ? fin : sb.Append(fin).ToString();
                    }
                    if (c == '\\')
                    {
                        if (sb == null) sb = new StringBuilder();
                        sb.Append(t, d, p - d);
                        p++;
                        if (p >= t.Length) throw Faute("chaîne non fermée");
                        char e = t[p++];
                        switch (e)
                        {
                            case 'n': sb.Append('\n'); break;
                            case 'r': sb.Append('\r'); break;
                            case 't': sb.Append('\t'); break;
                            case 'b': sb.Append('\b'); break;
                            case 'f': sb.Append('\f'); break;
                            case 'u':
                                if (p + 4 > t.Length) throw Faute("\\u incomplet");
                                int code;
                                if (!int.TryParse(t.Substring(p, 4), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out code)) throw Faute("\\u illisible");
                                sb.Append((char)code);
                                p += 4;
                                break;
                            default: sb.Append(e); break;
                        }
                        d = p;
                        continue;
                    }
                    p++;
                }
            }

            JsonObjet Objet()
            {
                var o = new JsonObjet();
                p++;
                profondeur++;
                Blancs();
                if (p < t.Length && t[p] == '}') { p++; profondeur--; return o; }
                while (true)
                {
                    Blancs();
                    if (p >= t.Length || t[p] != '"') throw Faute("clé attendue");
                    int debutCle = p;
                    string cle = Chaine();
                    Blancs();
                    if (p >= t.Length || t[p] != ':') throw Faute("deux-points attendus");
                    p++;
                    Blancs();
                    int debutValeur = p;
                    object v = Valeur();
                    if (profondeur == 1 && MembresRacine != null)
                        MembresRacine.Add(new JsonMembre { Cle = cle, DebutCle = debutCle, DebutValeur = debutValeur, FinValeur = p });
                    o[cle] = v;
                    Blancs();
                    if (p >= t.Length) throw Faute("objet non fermé");
                    if (t[p] == ',') { p++; continue; }
                    if (t[p] == '}') { p++; profondeur--; return o; }
                    throw Faute("virgule ou accolade attendue");
                }
            }

            List<object> Tableau()
            {
                var l = new List<object>();
                p++;
                profondeur++;
                Blancs();
                if (p < t.Length && t[p] == ']') { p++; profondeur--; return l; }
                while (true)
                {
                    l.Add(Valeur());
                    Blancs();
                    if (p >= t.Length) throw Faute("tableau non fermé");
                    if (t[p] == ',') { p++; continue; }
                    if (t[p] == ']') { p++; profondeur--; return l; }
                    throw Faute("virgule ou crochet attendu");
                }
            }
        }

        public static object Lire(string texte)
        {
            return new Lecteur(texte ?? "").Tout();
        }

        public static bool Essayer(string texte, out object valeur)
        {
            try { valeur = Lire(texte); return true; }
            catch { valeur = null; return false; }
        }

        // Lit un objet et dit où sont, dans le texte, les membres de son premier niveau.
        public static JsonObjet LireAvecPlaces(string texte, out List<JsonMembre> membres)
        {
            var l = new Lecteur(texte ?? "");
            l.MembresRacine = new List<JsonMembre>();
            object v = l.Tout();
            membres = l.MembresRacine;
            return v as JsonObjet;
        }

        // ---------- Écriture ----------

        public static string Ecrire(object valeur, bool indente = true, bool asciiSeul = false)
        {
            var sb = new StringBuilder();
            Ecrire(sb, valeur, indente, 0, asciiSeul);
            if (indente) sb.Append("\r\n");
            return sb.ToString();
        }

        static void Ecrire(StringBuilder sb, object v, bool indente, int niveau, bool ascii)
        {
            if (v == null) { sb.Append("null"); return; }
            if (v is string) { EcrireChaine(sb, (string)v, ascii); return; }
            if (v is bool) { sb.Append((bool)v ? "true" : "false"); return; }
            if (v is int || v is long || v is uint || v is short || v is ushort || v is byte || v is ulong)
            {
                sb.Append(Convert.ToString(v, CultureInfo.InvariantCulture));
                return;
            }
            if (v is double || v is float || v is decimal)
            {
                double d = Convert.ToDouble(v, CultureInfo.InvariantCulture);
                if (double.IsNaN(d) || double.IsInfinity(d)) sb.Append("null");
                else sb.Append(d.ToString("R", CultureInfo.InvariantCulture));
                return;
            }
            var o = v as JsonObjet;
            if (o != null)
            {
                if (o.Count == 0) { sb.Append("{}"); return; }
                sb.Append('{');
                bool premier = true;
                foreach (var kv in o)
                {
                    if (!premier) sb.Append(',');
                    premier = false;
                    Retour(sb, indente, niveau + 1);
                    EcrireChaine(sb, kv.Key, ascii);
                    sb.Append(indente ? ": " : ":");
                    Ecrire(sb, kv.Value, indente, niveau + 1, ascii);
                }
                Retour(sb, indente, niveau);
                sb.Append('}');
                return;
            }
            var dico = v as IDictionary<string, object>;
            if (dico != null)
            {
                var copie = new JsonObjet();
                foreach (var kv in dico) copie[kv.Key] = kv.Value;
                Ecrire(sb, copie, indente, niveau, ascii);
                return;
            }
            var liste = v as IEnumerable;
            if (liste != null)
            {
                bool vide = true;
                sb.Append('[');
                foreach (object e in liste)
                {
                    if (!vide) sb.Append(',');
                    vide = false;
                    Retour(sb, indente, niveau + 1);
                    Ecrire(sb, e, indente, niveau + 1, ascii);
                }
                if (!vide) Retour(sb, indente, niveau);
                sb.Append(']');
                return;
            }
            EcrireChaine(sb, Convert.ToString(v, CultureInfo.InvariantCulture), ascii);
        }

        static void Retour(StringBuilder sb, bool indente, int niveau)
        {
            if (!indente) return;
            sb.Append("\r\n");
            sb.Append(' ', niveau * 2);
        }

        public static string Chaine(string s, bool ascii = false)
        {
            var sb = new StringBuilder();
            EcrireChaine(sb, s, ascii);
            return sb.ToString();
        }

        static void EcrireChaine(StringBuilder sb, string s, bool ascii)
        {
            sb.Append('"');
            foreach (char c in s)
            {
                switch (c)
                {
                    case '"': sb.Append("\\\""); break;
                    case '\\': sb.Append("\\\\"); break;
                    case '\n': sb.Append("\\n"); break;
                    case '\r': sb.Append("\\r"); break;
                    case '\t': sb.Append("\\t"); break;
                    default:
                        if (c < 0x20 || (ascii && c > 0x7E)) sb.Append("\\u").Append(((int)c).ToString("x4"));
                        else sb.Append(c);
                        break;
                }
            }
            sb.Append('"');
        }

        // ---------- Lecture tolérante : tout champ peut manquer ou être d'un autre type ----------

        public static object Champ(object o, string cle)
        {
            var j = o as JsonObjet;
            return j == null ? null : j[cle];
        }

        public static JsonObjet Obj(object o, string cle) { return Champ(o, cle) as JsonObjet; }
        public static List<object> Liste(object o, string cle) { return Champ(o, cle) as List<object>; }

        public static string Txt(object o, string cle, string defaut = null)
        {
            object v = Champ(o, cle);
            if (v == null) return defaut;
            if (v is string) return (string)v;
            if (v is bool) return (bool)v ? "true" : "false";
            if (v is long || v is double) return Convert.ToString(v, CultureInfo.InvariantCulture);
            return defaut;
        }

        public static long? Entier(object o, string cle)
        {
            object v = Champ(o, cle);
            if (v is long) return (long)v;
            if (v is double) { double d = (double)v; if (!double.IsNaN(d) && Math.Abs(d) < 9e18) return (long)Math.Round(d); }
            if (v is string)
            {
                long l;
                if (long.TryParse((string)v, NumberStyles.Integer, CultureInfo.InvariantCulture, out l)) return l;
            }
            return null;
        }

        public static double? Reel(object o, string cle)
        {
            object v = Champ(o, cle);
            if (v is long) return (long)v;
            if (v is double) return (double)v;
            if (v is string)
            {
                double d;
                if (double.TryParse((string)v, NumberStyles.Float, CultureInfo.InvariantCulture, out d)) return d;
            }
            return null;
        }

        public static bool? Bool(object o, string cle)
        {
            object v = Champ(o, cle);
            if (v is bool) return (bool)v;
            if (v is long) return (long)v != 0;
            if (v is string)
            {
                string s = ((string)v).Trim().ToLowerInvariant();
                if (s == "true" || s == "1" || s == "oui" || s == "yes") return true;
                if (s == "false" || s == "0" || s == "non" || s == "no") return false;
            }
            return null;
        }
    }
}
