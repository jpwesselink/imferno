#!/bin/sh
# Makes the TEST-ONLY keys and certificates of the XML signature tests.
# The private keys here were generated for the tests and sign nothing else;
# they are not secret. Rerunning makes new ones and the tests still pass:
# they sign their documents with whatever keys are here, except
# signed-by-openssl.xml, which make-signed.sh signs again.
#
#   root-ca   self-signed root
#   signer    issued by root-ca: signs the test documents
#   other     self-signed, another key: the "wrong certificate" cases
set -eu
cd "$(dirname "$0")"
days=36500

openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out test-only-root-ca.key.pem
openssl req -x509 -new -key test-only-root-ca.key.pem -sha256 -days $days \
  -subj "/O=imferno test/OU=test.imferno/CN=.root.test-only/dnQualifier=dGVzdCByb290IGNhIGRucQ=" \
  -addext "basicConstraints=critical,CA:true" -addext "keyUsage=critical,keyCertSign,cRLSign" \
  -set_serial 4097 -out test-only-root-ca.cert.pem

printf 'basicConstraints=critical,CA:false\nkeyUsage=critical,digitalSignature,keyEncipherment\n' > signer.ext
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out test-only-signer.key.pem
openssl req -new -key test-only-signer.key.pem \
  -subj "/O=imferno test/OU=test.imferno/CN=CS.signer.test-only/dnQualifier=dGVzdCBzaWduZXIgZG5xdWFsaQ=" \
  -out signer.csr
openssl x509 -req -in signer.csr -CA test-only-root-ca.cert.pem -CAkey test-only-root-ca.key.pem \
  -sha256 -days $days -set_serial 123456789012345678901234567890 \
  -extfile signer.ext -out test-only-signer.cert.pem
rm signer.csr signer.ext

openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out test-only-other.key.pem
openssl req -x509 -new -key test-only-other.key.pem -sha256 -days $days \
  -subj "/O=imferno test/CN=other.test-only" -set_serial 7 -out test-only-other.cert.pem

# Only the signer key is used by the tests.
rm test-only-root-ca.key.pem test-only-other.key.pem
