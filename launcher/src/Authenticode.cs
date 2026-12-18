// HNH Launcher 1.6.0 : la signature Authenticode d'un fichier de tiers (plan 1.6.0, A.4 ; points de revue C.4).
//
// Les runtimes pris à leur source officielle (Agility SDK, DLSS, FSR) sont d'abord contrôlés par leur SHA-256, fixé
// dans le manifeste signé : c'est la garantie principale. Authenticode s'y ajoute : WinVerifyTrust (wintrust.dll,
// WINTRUST_ACTION_GENERIC_VERIFY_V2), puis le nom (CN) du certificat du signataire, comparé à celui qui est attendu
// (« Microsoft Corporation », « NVIDIA Corporation », « Advanced Micro Devices »).
// La révocation n'est pas consultée en ligne (WTD_REVOKE_NONE ; point à trancher en revue, plan A.4) et la première
// vérification n'utilise que ce que Windows a déjà (WTD_CACHE_ONLY_URL_RETRIEVAL). Interrupteur ChaineEnLigne (oui par
// défaut) : si Windows ne connaît pas encore la racine du certificat (PC neuf), une deuxième vérification le laisse la
// chercher, comme il le fait pour tout programme signé ; aucun réglage de Windows n'est changé. Rien n'est affiché
// (WTD_UI_NONE), rien n'est exécuté : le fichier est seulement lu.
using System;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Security.Cryptography.X509Certificates;

namespace Hnh
{
    static class Authenticode
    {
        static readonly Guid VerifierV2 = new Guid("00AAC56B-CD44-11d0-8CC2-00C04FC295EE");   // WINTRUST_ACTION_GENERIC_VERIFY_V2
        const uint WTD_UI_NONE = 2, WTD_REVOKE_NONE = 0, WTD_CHOICE_FILE = 1;
        const uint WTD_STATEACTION_VERIFY = 1, WTD_STATEACTION_CLOSE = 2;
        const uint WTD_REVOCATION_CHECK_NONE = 0x10, WTD_CACHE_ONLY_URL_RETRIEVAL = 0x1000, WTD_DISABLE_MD2_MD4 = 0x2000;
        const uint CERT_E_UNTRUSTEDROOT = 0x800B0109, CERT_E_CHAINING = 0x800B010A;

        // Interrupteur : sur une racine inconnue ou une chaîne incomplète, deuxième vérification avec la recherche du
        // certificat manquant par Windows (false : le cache seulement).
        public static bool ChaineEnLigne = true;

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        struct WINTRUST_FILE_INFO
        {
            public uint cbStruct;
            [MarshalAs(UnmanagedType.LPWStr)] public string pcwszFilePath;
            public IntPtr hFile;
            public IntPtr pgKnownSubject;
        }

        [StructLayout(LayoutKind.Sequential)]
        struct WINTRUST_DATA
        {
            public uint cbStruct;
            public IntPtr pPolicyCallbackData;
            public IntPtr pSIPClientData;
            public uint dwUIChoice;
            public uint fdwRevocationChecks;
            public uint dwUnionChoice;
            public IntPtr pFile;
            public uint dwStateAction;
            public IntPtr hWVTStateData;
            public IntPtr pwszURLReference;
            public uint dwProvFlags;
            public uint dwUIContext;
            public IntPtr pSignatureSettings;
        }

        [DllImport("wintrust.dll", ExactSpelling = true, SetLastError = false)]
        static extern int WinVerifyTrust(IntPtr hwnd, [MarshalAs(UnmanagedType.LPStruct)] Guid pgActionID, IntPtr pWVTData);

        // Le résultat de WinVerifyTrust pour ce fichier : 0 si la signature est valide et de confiance.
        public static int Confiance(string fichier)
        {
            int r = Confiance(fichier, true);
            if (ChaineEnLigne && ((uint)r == CERT_E_UNTRUSTEDROOT || (uint)r == CERT_E_CHAINING)) r = Confiance(fichier, false);
            return r;
        }

        static int Confiance(string fichier, bool cacheSeulement)
        {
            var info = new WINTRUST_FILE_INFO { cbStruct = (uint)Marshal.SizeOf(typeof(WINTRUST_FILE_INFO)), pcwszFilePath = fichier };
            IntPtr pInfo = Marshal.AllocHGlobal(Marshal.SizeOf(typeof(WINTRUST_FILE_INFO)));
            IntPtr pDonnees = Marshal.AllocHGlobal(Marshal.SizeOf(typeof(WINTRUST_DATA)));
            try
            {
                Marshal.StructureToPtr(info, pInfo, false);
                var d = new WINTRUST_DATA
                {
                    cbStruct = (uint)Marshal.SizeOf(typeof(WINTRUST_DATA)),
                    dwUIChoice = WTD_UI_NONE,
                    fdwRevocationChecks = WTD_REVOKE_NONE,
                    dwUnionChoice = WTD_CHOICE_FILE,
                    pFile = pInfo,
                    dwStateAction = WTD_STATEACTION_VERIFY,
                    dwProvFlags = WTD_REVOCATION_CHECK_NONE | (cacheSeulement ? WTD_CACHE_ONLY_URL_RETRIEVAL : 0u) | WTD_DISABLE_MD2_MD4
                };
                Marshal.StructureToPtr(d, pDonnees, false);
                int r = WinVerifyTrust(new IntPtr(-1), VerifierV2, pDonnees);
                // (Toujours fermer l'état ouvert par la vérification.)
                d = (WINTRUST_DATA)Marshal.PtrToStructure(pDonnees, typeof(WINTRUST_DATA));
                d.dwStateAction = WTD_STATEACTION_CLOSE;
                Marshal.StructureToPtr(d, pDonnees, true);
                WinVerifyTrust(new IntPtr(-1), VerifierV2, pDonnees);
                return r;
            }
            finally
            {
                Marshal.DestroyStructure(pInfo, typeof(WINTRUST_FILE_INFO));
                Marshal.FreeHGlobal(pInfo);
                Marshal.FreeHGlobal(pDonnees);
            }
        }

        // Le nom (CN) du certificat qui a signé ce fichier ; null s'il n'est pas signé.
        public static string Signataire(string fichier)
        {
            try
            {
                using (var c = new X509Certificate2(X509Certificate.CreateFromSignedFile(fichier)))
                    return c.GetNameInfo(X509NameType.SimpleName, false);
            }
            catch (CryptographicException) { return null; }
        }

        // null si le fichier porte une signature Authenticode valide, de confiance pour Windows, et signée par
        // « attendu » (le CN, sans distinction de casse) ; sinon la raison.
        public static string Verifier(string fichier, string attendu)
        {
            if (string.IsNullOrWhiteSpace(attendu)) return "aucun signataire attendu";
            if (!File.Exists(fichier)) return "fichier absent";
            int r;
            try { r = Confiance(fichier); }
            catch (Exception e) when (e is DllNotFoundException || e is EntryPointNotFoundException) { return "contrôle Authenticode impossible sur ce PC (" + e.Message + ")"; }
            if (r != 0) return "signature Authenticode absente ou refusée par Windows (" + Phrase(r) + ")";
            string s = Signataire(fichier);
            if (s == null) return "signataire illisible";
            if (!string.Equals(s.Trim(), attendu.Trim(), StringComparison.OrdinalIgnoreCase)) return "signé par « " + s + " » au lieu de « " + attendu + " »";
            return null;
        }

        static string Phrase(int r)
        {
            switch ((uint)r)
            {
                case 0x800B0100: return "aucune signature";                                   // TRUST_E_NOSIGNATURE
                case 0x80096010: return "le fichier a été modifié après sa signature";        // TRUST_E_BAD_DIGEST
                case 0x800B0109: return "certificat d'une racine non reconnue";               // CERT_E_UNTRUSTEDROOT
                case 0x800B0101: return "certificat expiré";                                  // CERT_E_EXPIRED
                case 0x800B010C: return "certificat révoqué";                                 // CERT_E_REVOKED
                case 0x80092026: return "signature d'un type non accepté";                    // CRYPT_E_SECURITY_SETTINGS
                case 0x800B0003: return "type de fichier non signable";                       // TRUST_E_SUBJECT_FORM_UNKNOWN
                case 0x800B0004: return "fichier non reconnu par Windows";                    // TRUST_E_SUBJECT_NOT_TRUSTED
                case 0x80096019: return "chaîne de certificats incomplète";                   // TRUST_E_BASIC_CONSTRAINTS
                case 0x800B010A: return "chaîne de certificats incomplète";                   // CERT_E_CHAINING
                default: return "code 0x" + ((uint)r).ToString("X8") + (r != 0 ? ", " + new Win32Exception(r).Message : "");
            }
        }
    }
}
