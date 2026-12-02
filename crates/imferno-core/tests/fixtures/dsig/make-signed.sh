#!/bin/sh
# Signs signed-cpl.xml and signed-pkl.xml with the TEST-ONLY signer key,
# without imferno: canonical XML from libxml2 (xmllint --c14n) and the RSA
# signature from openssl. The tests check that imferno verifies them, so
# its canonicalization is checked against another implementation.
#
# xmllint --c14n keeps comments, so the documents have none. The
# SignedInfo is canonicalized as a document of its own that declares the
# namespaces and the xml:lang it inherits in the signed document, which is
# what canonicalizing it as a subset of that document gives.
set -eu
cd "$(dirname "$0")"
DS=http://www.w3.org/2000/09/xmldsig#

cert_b64() { grep -v -- '-----' "$1" | tr -d '\n'; }
serial_dec() {
  hex=$(openssl x509 -in "$1" -noout -serial | cut -d= -f2)
  echo "ibase=16; $hex" | bc | tr -d '\\\n'
}
issuer_2253() { openssl x509 -in "$1" -noout -issuer -nameopt RFC2253 | sed 's/^issuer=//'; }

x509data() {
  printf '<ds:X509Data><ds:X509IssuerSerial><ds:X509IssuerName>%s</ds:X509IssuerName><ds:X509SerialNumber>%s</ds:X509SerialNumber></ds:X509IssuerSerial><ds:X509Certificate>%s</ds:X509Certificate></ds:X509Data>' \
    "$(issuer_2253 "$1")" "$(serial_dec "$1")" "$(cert_b64 "$1")"
}

# sign NAME NAMESPACE-DECLARATIONS DIGEST-URI DIGEST-ALG HEAD TAIL
sign() {
  name=$1 nsdecls=$2 digest_uri=$3 digest_alg=$4 head=$5 tail=$6
  printf '%s%s' "$head" "$tail" > tmp-unsigned.xml
  digest=$(xmllint --c14n tmp-unsigned.xml | openssl dgst -"$digest_alg" -binary | base64)
  si_body=$(printf '\n    <ds:CanonicalizationMethod Algorithm="http://www.w3.org/TR/2001/REC-xml-c14n-20010315"/>\n    <ds:SignatureMethod Algorithm="http://www.w3.org/2001/04/xmldsig-more#rsa-sha256"/>\n    <ds:Reference URI="">\n      <ds:Transforms><ds:Transform Algorithm="%senveloped-signature"/></ds:Transforms>\n      <ds:DigestMethod Algorithm="%s"/>\n      <ds:DigestValue>%s</ds:DigestValue>\n    </ds:Reference>\n  ' "$DS" "$digest_uri" "$digest")
  printf '<ds:SignedInfo %s xml:lang="en">%s</ds:SignedInfo>' "$nsdecls" "$si_body" > tmp-si.xml
  sigval=$(xmllint --c14n tmp-si.xml | openssl dgst -sha256 -sign test-only-signer.key.pem | base64 | tr -d '\n')
  printf '%s<ds:Signature><ds:SignedInfo>%s</ds:SignedInfo>\n  <ds:SignatureValue>%s</ds:SignatureValue>\n  <ds:KeyInfo>%s%s</ds:KeyInfo></ds:Signature>%s' \
    "$head" "$si_body" "$sigval" "$(x509data test-only-signer.cert.pem)" "$(x509data test-only-root-ca.cert.pem)" "$tail" > "$name"
  rm tmp-unsigned.xml tmp-si.xml
}

SIGNER=$(printf '<Signer><ds:X509Data><ds:X509IssuerSerial><ds:X509IssuerName>%s</ds:X509IssuerName><ds:X509SerialNumber>%s</ds:X509SerialNumber></ds:X509IssuerSerial></ds:X509Data></Signer>' \
  "$(issuer_2253 test-only-signer.cert.pem)" "$(serial_dec test-only-signer.cert.pem)")

CPL_NS=http://www.smpte-ra.org/schemas/2067-3/2016
CPL_HEAD=$(cat <<EOF
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<?imferno test-only fixture?>
<CompositionPlaylist xml:lang="en" xmlns:ds="$DS" xmlns="$CPL_NS" xmlns:cc="http://www.smpte-ra.org/schemas/2067-2/2016">
  <Id>urn:uuid:8ad4cbe2-4a3d-4b7e-9f2a-3c0d8e7f6a51</Id>
  <Annotation language="en" z="last" a="first">Tom &amp; Jerry &lt;cut&gt; "quoted" 'single' &#169; &#x1F3AC; a&#13;b</Annotation>
  <IssueDate>2026-01-02T03:04:05Z</IssueDate>
  <Issuer><![CDATA[imferno <test> & co]]></Issuer>
  <ContentTitle xmlns:cc="http://www.smpte-ra.org/schemas/2067-2/2016" cc:x="tab	and
newline">Test</ContentTitle>
  <ExtensionProperties><cc:Empty/><Other xmlns="urn:other"><Inner xmlns=""/></Other></ExtensionProperties>
  <?keep this processing instruction?>
  $SIGNER

EOF
)
CPL_TAIL=$(printf '\n</CompositionPlaylist>\n')
sign signed-cpl.xml "xmlns=\"$CPL_NS\" xmlns:ds=\"$DS\" xmlns:cc=\"http://www.smpte-ra.org/schemas/2067-2/2016\"" http://www.w3.org/2001/04/xmlenc#sha256 sha256 "$CPL_HEAD" "$CPL_TAIL"

PKL_NS=http://www.smpte-ra.org/schemas/2067-2/2016/PKL
PKL_HEAD=$(cat <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<PackingList xmlns="$PKL_NS" xmlns:ds="$DS" xml:lang="en">
  <Id>urn:uuid:3f1a2b3c-4d5e-4f60-8a7b-9c0d1e2f3a4b</Id>
  <IssueDate>2026-01-02T03:04:05Z</IssueDate>
  <Issuer>imferno test</Issuer>
  <Creator>make-signed.sh</Creator>
  <AssetList>
    <Asset>
      <Id>urn:uuid:8ad4cbe2-4a3d-4b7e-9f2a-3c0d8e7f6a51</Id>
      <Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash>
      <Size>1</Size>
      <Type>text/xml</Type>
      <HashAlgorithm Algorithm="http://www.w3.org/2000/09/xmldsig#sha1"/>
    </Asset>
  </AssetList>
  $SIGNER

EOF
)
PKL_TAIL=$(printf '\n</PackingList>\n')
sign signed-pkl.xml "xmlns=\"$PKL_NS\" xmlns:ds=\"$DS\"" http://www.w3.org/2000/09/xmldsig#sha1 sha1 "$PKL_HEAD" "$PKL_TAIL"
