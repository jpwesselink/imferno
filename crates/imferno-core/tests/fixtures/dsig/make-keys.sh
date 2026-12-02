#!/bin/sh
# Makes the TEST-ONLY keys and certificates of the XML signature tests.
# The private keys here were generated for the tests and sign nothing else;
# they are not secret. Rerunning makes new ones; then run make-signed.sh,
# which signs signed-cpl.xml and signed-pkl.xml again. The other tests sign
# their documents with whatever keys are here.
#
#   root-ca          self-signed root, ST 430-2 profile
#   signer           issued by root-ca, ST 430-2 profile: signs the test
#                    documents (its key is kept)
#   other            self-signed, another key: the "wrong certificate" cases
#   same-name-root   self-signed, another key, the subject of root-ca: the
#                    issuer lookup cases
#   bad-key          issued by root-ca; breaks the profile with its
#                    signature algorithm (SHA-1), key (1024 bits, e = 3),
#                    serial number (over 64 bits) and validity (beyond the
#                    root's)
#   bad-names        issued by root-ca; breaks the profile with its subject
#                    name (CountryName, no OrganizationUnitName, a UTF8String
#                    OrganizationName that is not the root's, a CommonName
#                    without a role, a dnQualifier that is not its key's),
#                    its key usage (keyCertSign), a missing
#                    AuthorityKeyIdentifier and an unknown critical extension
#   bad-ca           issued by root-ca; a CA without pathLenConstraint and
#                    with digitalSignature in its key usage
set -eu
cd "$(dirname "$0")"

# The ST 430-2 §5.4 thumbprint of the public key of a private key file, with
# '/' and '+' escaped for -subj.
thumb() {
  openssl pkey -in "$1" -pubout -outform DER |
    openssl rsa -pubin -inform DER -RSAPublicKey_out -outform DER 2>/dev/null |
    openssl dgst -sha1 -binary | base64 | sed 's,[/+],\\&,g'
}
key() { openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:"${2:-2048}" ${3:+-pkeyopt rsa_keygen_pubexp:$3} -out "$1" 2>/dev/null; }
# Names as PrintableString (ST 430-2 §5.3), or UTF8String with MASK=utf8only.
cnf() { printf '[req]\ndistinguished_name=dn\nstring_mask=%s\n[dn]\n' "${MASK:-nombstr}" > req.cnf; }
# issue NAME SUBJECT SERIAL NOT-BEFORE NOT-AFTER EXTENSIONS [DIGEST]
issue() {
  cnf
  openssl req -new -config req.cnf -key "test-only-$1.key.pem" -subj "$2" -out tmp.csr
  printf '%b' "$6" > tmp.ext
  openssl x509 -req -in tmp.csr -CA test-only-root-ca.cert.pem -CAkey test-only-root-ca.key.pem \
    -"${7:-sha256}" -set_serial "$3" -not_before "$4" -not_after "$5" -extfile tmp.ext \
    -out "test-only-$1.cert.pem" 2>/dev/null
  rm tmp.csr tmp.ext req.cnf
}
O="/O=imferno test.test-only"

key test-only-root-ca.key.pem
ROOT_DNQ=$(thumb test-only-root-ca.key.pem)
cnf
openssl req -x509 -new -config req.cnf -key test-only-root-ca.key.pem -sha256 \
  -not_before 20250101000000Z -not_after 21250101000000Z \
  -subj "$O/OU=test.imferno/CN=.root.test-only/dnQualifier=$ROOT_DNQ" \
  -addext "basicConstraints=critical,CA:true,pathlen:1" -addext "keyUsage=critical,keyCertSign" \
  -addext "subjectKeyIdentifier=hash" -addext "authorityKeyIdentifier=keyid:always" \
  -set_serial 4097 -out test-only-root-ca.cert.pem
rm req.cnf

LEAF='basicConstraints=critical,CA:false\nkeyUsage=critical,digitalSignature,keyEncipherment\nsubjectKeyIdentifier=hash\nauthorityKeyIdentifier=keyid:always\n'
key test-only-signer.key.pem
issue signer "$O/OU=test.imferno/CN=CS.signer.test-only/dnQualifier=$(thumb test-only-signer.key.pem)" \
  1234567890123456789 20250102000000Z 21241231000000Z "$LEAF"

key test-only-bad-key.key.pem 1024 3
issue bad-key "$O/OU=test.imferno/CN=CS.bad-key.test-only/dnQualifier=$(thumb test-only-bad-key.key.pem)" \
  123456789012345678901234567890 20250102000000Z 21300101000000Z "$LEAF" sha1

key test-only-bad-names.key.pem
(MASK=utf8only; issue bad-names "/C=NL/O=someone else/CN=bad-names.test-only/dnQualifier=dGVzdCBzaWduZXIgZG5xdWFsaQ=" \
  4099 20250102000000Z 21241231000000Z \
  'basicConstraints=critical,CA:false\nkeyUsage=critical,digitalSignature,keyCertSign\n1.3.6.1.4.1.99999.1=critical,ASN1:NULL\n')

key test-only-bad-ca.key.pem
issue bad-ca "$O/OU=test.imferno/CN=.bad-ca.test-only/dnQualifier=$(thumb test-only-bad-ca.key.pem)" \
  4100 20250102000000Z 21241231000000Z \
  'basicConstraints=critical,CA:true\nkeyUsage=critical,keyCertSign,digitalSignature\nsubjectKeyIdentifier=hash\nauthorityKeyIdentifier=keyid:always\n'

key test-only-other.key.pem
openssl req -x509 -new -key test-only-other.key.pem -sha256 -days 36500 \
  -subj "/O=imferno test/CN=other.test-only" -set_serial 7 -out test-only-other.cert.pem

key test-only-same-name-root.key.pem
cnf
openssl req -x509 -new -config req.cnf -key test-only-same-name-root.key.pem -sha256 \
  -not_before 20250101000000Z -not_after 21250101000000Z \
  -subj "$O/OU=test.imferno/CN=.root.test-only/dnQualifier=$ROOT_DNQ" \
  -addext "basicConstraints=critical,CA:true,pathlen:1" -addext "keyUsage=critical,keyCertSign" \
  -set_serial 4098 -out test-only-same-name-root.cert.pem
rm req.cnf

# Only the signer key is used by the tests.
rm -f test-only-root-ca.key.pem test-only-other.key.pem test-only-same-name-root.key.pem \
  test-only-bad-key.key.pem test-only-bad-names.key.pem test-only-bad-ca.key.pem
