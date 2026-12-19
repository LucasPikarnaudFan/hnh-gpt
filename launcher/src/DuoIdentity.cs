// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Security.Cryptography;
using System.Security.Cryptography.X509Certificates;

namespace Hnh {
 // A fresh TLS identity per role. No system certificate store, files, shell, or CLI parameters.
 internal static class DuoIdentity {
  internal static object Create(bool guest){
   string name=guest?"hnh-p2.local":"hnh-p1.local";
   var opts=new CngKeyCreationParameters{ExportPolicy=CngExportPolicies.AllowPlaintextExport|CngExportPolicies.AllowExport,KeyUsage=CngKeyUsages.Signing};
   using(var key=CngKey.Create(CngAlgorithm.ECDsaP256,null,opts))
   using(var signer=new ECDsaCng(key)){
    if(!key.IsEphemeral)throw new CryptographicException();
    var req=new CertificateRequest("CN="+name,signer,HashAlgorithmName.SHA256);
    var san=new SubjectAlternativeNameBuilder();san.AddDnsName(name);
    req.CertificateExtensions.Add(san.Build());
    req.CertificateExtensions.Add(new X509BasicConstraintsExtension(false,false,0,true));
    req.CertificateExtensions.Add(new X509KeyUsageExtension(X509KeyUsageFlags.DigitalSignature,true));
    req.CertificateExtensions.Add(new X509EnhancedKeyUsageExtension(new OidCollection{new Oid(guest?"1.3.6.1.5.5.7.3.2":"1.3.6.1.5.5.7.3.1")},false));
    var now=DateTimeOffset.UtcNow;
    using(var cert=req.CreateSelfSigned(now.AddMinutes(-2),now.AddHours(24))){
     var bytes=key.Export(CngKeyBlobFormat.Pkcs8PrivateBlob);
     try{return new{cert=Convert.ToBase64String(cert.RawData),key=Convert.ToBase64String(bytes)};}
     finally{Array.Clear(bytes,0,bytes.Length);}
    }
   }
  }
 }
}
