"""Generate crates/imferno-core/src/mxf/ttml_charset_data.rs.

Usage: python3 scripts/gen-imsc-charsets.py <cache dir> <output file>

Inputs: the Annex B tables of the local IMSC 1.0 and 1.1 HTML (code points
only), CLDR JSON (29.0.0 for IMSC 1.0, 34.0.0 for IMSC 1.1) for the languages
Table 2 lists, and Unicode Scripts.txt for the scripts the Hypothetical Render
Model names. The IMSC HTML is read from ~/projects/specs/w3c (it is not
in the repository); only code points are taken from it. CLDR and
Scripts.txt are downloaded into the cache directory, and each file is
checked against the SHA-256 pinned in PINNED below.

IMSC 1.0 and 1.1 cite [UNICODE] undated, linking to its latest version.
Scripts.txt of Unicode 16.0.0 is used for both editions: the release that
was current when this data was generated, not the one current when each
edition became a Recommendation (8.0.0 for IMSC 1.0, 11.0.0 for IMSC 1.1).
Taking the union with those releases would need them downloaded.

CLDR and the Unicode Character Database are Unicode data, used under the
Unicode License v3; the notice is in crates/imferno-core/LICENSE-UNICODE.
"""
import hashlib, html, json, os, re, sys, urllib.request

SPECS = os.path.expanduser("~/projects/specs/w3c")
UNICODE_VERSION = "16.0.0"
CACHE = sys.argv[1]
OUT = sys.argv[2]


def text_of(path):
    s = open(path, encoding="utf-8").read()
    s = re.sub(r"<script.*?</script>|<style.*?</style>", "", s, flags=re.S)
    s = re.sub(r"<(br|p|div|li|tr|h\d|dt|dd|table|pre)[^>]*>", "\n", s)
    s = re.sub(r"<td[^>]*>", "\n|", s)
    s = re.sub(r"<[^>]+>", "", s)
    return html.unescape(s)


CP = re.compile(r"U\+([0-9A-Fa-f]{4,6})(?:\s*[-–]\s*U\+([0-9A-Fa-f]{4,6}))?")


def ranges_in(chunk):
    out = []
    for m in CP.finditer(chunk):
        a = int(m.group(1), 16)
        b = int(m.group(2), 16) if m.group(2) else a
        out.append((a, b))
    return out


def tables(fname):
    s = text_of(os.path.join(SPECS, fname))
    i = s.index("Table 1.")
    j = s.index("Table 2 ", i)
    k = s.index("Table 2.", j)
    t1 = ranges_in(s[i:j])
    end = re.search(r"\n\s*C\.\s", s[k:]).start() + k
    body = s[k:end]
    rows = []
    for cell in body.split("\n|")[1:]:
        c = cell.strip()
        if re.match(r"^[a-z]{2,3}(\s*,\s*[a-z]{2,3})*$", c):
            rows.append(([x.strip() for x in c.split(",")], []))
        elif rows:
            rows[-1][1].extend(ranges_in(c))
    return t1, rows


def merge(rs):
    rs = sorted(rs)
    out = []
    for a, b in rs:
        if out and a <= out[-1][1] + 1:
            out[-1] = (out[-1][0], max(out[-1][1], b))
        else:
            out.append((a, b))
    return out


# SHA-256 of each downloaded input, by its name in the cache directory.
PINNED = {
    "29.0.0-ar-characters.json": "b2399c2016121b254892dd986fe763ba48f1996d8193ea9772f548c631865646",
    "29.0.0-ar-numbers.json": "366fb03a7638e01c7f84b54b6105041b449f760098b9299bc2bad43299629223",
    "29.0.0-bg-characters.json": "dc7cfd57ee2c7477909e021117f8e729f4a06307b09f656ff6b141cfa49eefe8",
    "29.0.0-bg-numbers.json": "8c809e4058895edd857d4dc4944d8ebb873b31c218cfd866b319c75aaa2abb26",
    "29.0.0-bs-characters.json": "97b53abf5401614192e0d93330d1d25a94e35a83212a63ad6fc44013e4e4ccea",
    "29.0.0-bs-numbers.json": "70f7aa265f976620d00fadc765caeb529e876e45605e8cbfeed31c2b0acd3f4b",
    "29.0.0-ca-characters.json": "3df65a58d4471d86045fee6cce053db04ca75b1d56371f2b639d7b2ac5e0c391",
    "29.0.0-ca-numbers.json": "459cf17a4ee0068573d20cff5a34035f911093e6cd1f2a8043f5dc5a98bd9809",
    "29.0.0-cs-characters.json": "e21cc52056d5407f72ef90a3adfc1810fd8a05ce6dff4a5793faf33bba2cd91d",
    "29.0.0-cs-numbers.json": "e7b808277489c84636114d32f6431d61a6dfb6cca37057a3a872c0cc73e50911",
    "29.0.0-da-characters.json": "9d3db880427f606c5d371ce3fbb1491782d04625dd2478f6cb97f7b6fca13726",
    "29.0.0-da-numbers.json": "dd69ee9ee29cb11ec276e858f3fc62f721b7a1e14761d5e45921f836373492a8",
    "29.0.0-de-characters.json": "c2759385385894866d59ae8667a753b91be56d1bae716482f312dfb0c7728ba2",
    "29.0.0-de-numbers.json": "e29d1838a0201f06ce24f90384e16a850dd616d4948f989f22b04f62d243614e",
    "29.0.0-el-characters.json": "a17fc4a5774fa09ed91cb13530aa6b9aeaf29fe755a04f87d28048b1b2e5a2e6",
    "29.0.0-el-numbers.json": "d613bf0796dabed137011df655d1ec554e47c18340325aec47aca8261852f554",
    "29.0.0-en-characters.json": "fb24fc8c09025c70df99ef649e12a0d67afcec0782ca42ef9d25023432d54e7f",
    "29.0.0-en-numbers.json": "4f071f0b9941b72cfe8aaf091abc3ca80cdf3f7cf8d967ff3cd1b0ebeddd458b",
    "29.0.0-es-characters.json": "360f141ceadf0ed08670ae5e3386bfdd9fb10623a312d5da7d756c8bf8320d8c",
    "29.0.0-es-numbers.json": "270bdd021a7adba9af21f984d66449cc44cac67eac52b525cefb2ee16868e75e",
    "29.0.0-et-characters.json": "d7c8a30341194bc95bb361fcc5dbacc58e25e9c6d257a435fb799556d0fae51d",
    "29.0.0-et-numbers.json": "7a5cfc3ffafc05cf9797c4b2b9e0660b433548138ac1016d4cbd6267b26e7da9",
    "29.0.0-fi-characters.json": "f59b3152a2112f726aa7ae14f94774293ae721827092b4c959972a4bf16731bd",
    "29.0.0-fi-numbers.json": "34727c5d0f60073951aa9cd6bc895c5592b09121809cd788f4e6c5902c5dd5ad",
    "29.0.0-fr-characters.json": "c4e7243199ef8ff756179a51f04416222383168a17782b3a2f74b69a716f2bdd",
    "29.0.0-fr-numbers.json": "fe18b5ba7b533b4448e4d6ad146d52768505cbb864106122a86cc7771d11595d",
    "29.0.0-he-characters.json": "cdb01f6f5856a0ee8c434e2d689528dfed2b02a68f00dd4259b68c6c962dde4a",
    "29.0.0-he-numbers.json": "1b064f1ae6cd1224db264c1de9f5e6fccaf8475d5986c4b5c757998ad16b3157",
    "29.0.0-hr-characters.json": "83e7b393c4569ef0234ed6a8f5f11255599905588304f8c93b139de1f9853d2b",
    "29.0.0-hr-numbers.json": "081a445fb929b1e08d86b566fd4b70fa78afd8a4e9cd618e579bb3c7f8f630e8",
    "29.0.0-hu-characters.json": "bc61d2a3b595eaff383dae2b5f9e35ba5dcbf1db9e5a2bb87b7394ffaa2283ed",
    "29.0.0-hu-numbers.json": "1f8ed25abaebcc9aaa2a4d85f5bc26a7397420db71e5a2c2113e2ea0f3a89f1a",
    "29.0.0-is-characters.json": "1ea76676b215ff136cf3b63f184f5005c033cb3b5f7f2922a0c6f761e1238892",
    "29.0.0-is-numbers.json": "8fa4facd54274bcb41566d14c86023e54e53af6dc0db7a85d0c90b2d101ed517",
    "29.0.0-it-characters.json": "3a4f552e24562b9254fb1e245203387f6de05ac17680865ffc57da78965768c8",
    "29.0.0-it-numbers.json": "28ab335ce1a54bf5218f5d3a05597f096d73de4055335ab446fe62f7f8b14f9a",
    "29.0.0-kk-characters.json": "42f65f5f44b5f99ec045b0f5b4b37750010d629ffb1ed3fae4827846e8cae99e",
    "29.0.0-kk-numbers.json": "7bb488723191e658305d9daa5dddb7a0477de84a5219f786b2f41a3317e5eee7",
    "29.0.0-lt-characters.json": "f46180e6f4f9fef4bea0d2e4ac598674e772242150887aee4b858d991e7dcfaf",
    "29.0.0-lt-numbers.json": "1d44f99d55678370e5b8c695815392f7bb3a39501faa467ba512e7ef4667d46d",
    "29.0.0-lv-characters.json": "db193e1ae249bd824a9f3f2b010a3f19c3433b707f1ccf9f2eb6db0d4664a63d",
    "29.0.0-lv-numbers.json": "dc33ac4bab0a1e411e093b3bbb7d0b931f42997b5fb6b2fe19618c19e8618fb1",
    "29.0.0-mk-characters.json": "c7f6bf67b22677b13e06dc04764e60eb0b121320f2abb1c27e0365ea735a6819",
    "29.0.0-mk-numbers.json": "7bbe8786fd6ecbb183a7b22ff917f0ad90dbf602e2a1f63ea894d0942b36dbc7",
    "29.0.0-nb-characters.json": "cc89fbd2e5f9bbb2ba2478fb8408be07eb0823dc122fe77bf270934f22c89f4e",
    "29.0.0-nb-numbers.json": "26045937755d2b4d95d131d351fa79d3e860d6d76183ba8cecec507d862a91cb",
    "29.0.0-nl-characters.json": "55588981604c3eebd1d39fa13ff28549f490d188f86a6c9e9328f022398835c6",
    "29.0.0-nl-numbers.json": "2a6042750c683c917d7c97118a6df9d4face499dadbea3dc67bdd0f9140aefef",
    "29.0.0-numberingSystems.json": "50f257aa3ce2fceb6adc7c478da516e27b094bdac120f31cc5bf8154c33db470",
    "29.0.0-pl-characters.json": "ca8ef71ae7244873e604aa3ff8c26c5a5fbd81b34392dd01438662dbeb37f4e8",
    "29.0.0-pl-numbers.json": "a6fbdc4629b23a348ad7bd9c9a5e8aebbe3f7cc1082afba5a96bcfe2c6895258",
    "29.0.0-pt-characters.json": "90c999978dd46ad3deb6ace0a502909fd1499ab80b54023362c6d724a8b8053a",
    "29.0.0-pt-numbers.json": "29ddef74d4801fbc0e3f4f24c51c74523a0de37141b61dea2652f7fc223b24d6",
    "29.0.0-ro-characters.json": "243e7541d14d43784b338b3a07bfcf6f05dfebc482eb639d4fe00e22c527fa87",
    "29.0.0-ro-numbers.json": "a0519832ee53d1c5c56c014bb396ddc9845dc1079a05ecc5fa7e78162343c3e1",
    "29.0.0-ru-characters.json": "6f141272f6651d850f201916be6d6b51b8492c8bfe90d2d8e4090a64db9037bc",
    "29.0.0-ru-numbers.json": "f25a170eee59e0690b9b38b45d3e2ed1c59353438a854c29622c1251793beaa2",
    "29.0.0-sk-characters.json": "65c15ff9e20b132e64b516db65b6e2304ac0500548e823fb881f7ec0f1e20cdc",
    "29.0.0-sk-numbers.json": "25175c9d86b470cd9fc4998c15c0485194c650e07a717b5f06bf8af254b04185",
    "29.0.0-sl-characters.json": "983090c38afbed74426314a1b0b262a05dfb382cabf1103c73d0fc39f8b2338a",
    "29.0.0-sl-numbers.json": "867ad0bfd62ac965597a9c28893aadabf70562488ae50381aed60fed08aecf6e",
    "29.0.0-sq-characters.json": "ecc245dbf58a109ee484675cddbe99ea2bb0fc3f3badcdd5d766f91608b89d2e",
    "29.0.0-sq-numbers.json": "45dd616fcdc70dbcda369493cc320de952b83510dfeadea0d505cd88694e5952",
    "29.0.0-sr-characters.json": "0d1c03d31cdd36f0e991e1ea3c472651cac4bbc17fb43290fa7bf5a68a5320ac",
    "29.0.0-sr-numbers.json": "39eedfb5fa80b19b45f05a938c958a2748d770a8013e1109de8a13f4a4f09e02",
    "29.0.0-sv-characters.json": "b159f3fbf3f1ab4644974a635af1aa980c6e6e68823e6e8142c5568b598e9247",
    "29.0.0-sv-numbers.json": "b365fd5185a556f181bc58489dac3f2c4e56526d0cf80ed77662e5292ea495dd",
    "29.0.0-tr-characters.json": "ba4d5c8f380778b33c7b93387bdd183dd6589e866cfda196d9afde8221c603be",
    "29.0.0-tr-numbers.json": "37ea9408cba5808f580f1e881b434baa1ae526a91d41063ae9f5d9d5ea5ead73",
    "29.0.0-uk-characters.json": "94a58d41f995bc8d1dc319b5cd9848747dd3af9a2fb84e4ac3e8758d94c2241b",
    "29.0.0-uk-numbers.json": "916d782a4157ca12b75524fdb14d717887d133cfee66f4d07c3b89ec2ed2881e",
    "34.0.0-ar-characters.json": "77c34af3bf6a66029eb3c61e67f68833021dcc82ddb31c5fd967ff753bbdeb48",
    "34.0.0-ar-numbers.json": "97733454caa0cb59653940ab11da8ab2a8eabb2ca133efcfab491f5cb1a4b24e",
    "34.0.0-bg-characters.json": "fa81ee8d6c99434843a72fe8a105cdefa43ac8953727b7ede28dcb97cfdef741",
    "34.0.0-bg-numbers.json": "d2710d404373bddb74618b897b0a388a4e879a015db794842cca1d9ffa01999c",
    "34.0.0-bs-characters.json": "d2d6b3d33e5af1ca02ef65d4769a0cedd5f83f38341197ad9b78e7d7baaa929e",
    "34.0.0-bs-numbers.json": "805d123d3923063c44ecd76406cb2c47a1b75ac8d4f4b9350357d99f6692ae6d",
    "34.0.0-ca-characters.json": "4b9534568e216a354a8d1a8ec615c8602761a461c232e584a59bc700137edb61",
    "34.0.0-ca-numbers.json": "42567e2cd427f170023248b828e28b82bdc7bc56143c2f800fd3ad7356c45ec4",
    "34.0.0-cs-characters.json": "882b31b9046b1505318c4473604c0e4adcd738a8053dead348f1709ded695af3",
    "34.0.0-cs-numbers.json": "6b4d3c572d33354bd3fb33bbebf2af4bf60c2134e99a26409c80a31d26da8e2e",
    "34.0.0-da-characters.json": "f821caa45cae1bdaa0d744b640b4feb71cc3f56fd77ef1d3cf903209a433a732",
    "34.0.0-da-numbers.json": "d08f23d6f3a8347a014f4b0abf2a185c006a0de5d68c8992d2df47dacfc92901",
    "34.0.0-de-characters.json": "15fc518faa79bac0c15c2ec63fae29ee6fa85c1df517f0951395ddd9273f4c77",
    "34.0.0-de-numbers.json": "d975ea52b2ad715c5ba1f3f639dd1d7890fca686d5434d33800f1fff0067e4c1",
    "34.0.0-el-characters.json": "254460805a4f8968c050365002d746aac2ed0b0c3dfb934eb5899a95d3d76776",
    "34.0.0-el-numbers.json": "374dadd94dc69538e93d941187732d8699cfeabadd21ea4a2eecb2e63dfe671c",
    "34.0.0-en-characters.json": "00f4f8031e5b9480cd2f51392533dcaab07a277b82b9b4086391b03d1564e781",
    "34.0.0-en-numbers.json": "687f5a6586de83865df38d077aa7cf3039234bf3b9045c7e6410d3702e37237a",
    "34.0.0-es-characters.json": "0ba07e555ddd7b56a23ff9f542d0212db1132214486b157257e8058c9a0902fe",
    "34.0.0-es-numbers.json": "10d7305cf149fd3e6eedb33b35585b651d072e5c639bc8da0e730a4832d4097f",
    "34.0.0-et-characters.json": "0d15a0a786a447f65816ee03e3337ee77f927a24fdacbee651343381be84f35a",
    "34.0.0-et-numbers.json": "924feef111b678caed2243f5d3bbf788ba77766149fb8ab77c86d629bbc77af6",
    "34.0.0-fi-characters.json": "b0da5a711aab46578b4f9b16bc69d107e620e400d0c932a41f3e4917a8ffa26f",
    "34.0.0-fi-numbers.json": "4a7aa735d3ab677036055873e5ff3635c8fe6489da8278846108a439779c8000",
    "34.0.0-fr-characters.json": "cdfd36b2db2f81834fd948a56f440ee51ecda25355a6f1f399af5952bd4f8d19",
    "34.0.0-fr-numbers.json": "ff3a230c69e8f1bca7ee6fc627c5e99897ed633393169e99bd6484c4dbeb2ff2",
    "34.0.0-he-characters.json": "ff8d1dce53b51e667d801e227895e3180fa6cc71b09341b35ff34800f0dff29a",
    "34.0.0-he-numbers.json": "55ecff5fba2cee817c5e5db0fb9221601b534da4e4be82324b8803f389c2ce79",
    "34.0.0-hr-characters.json": "ed3dbc0b5289134f4417e1595f54efb0606517ca04f24516abc60c30c8f1e752",
    "34.0.0-hr-numbers.json": "e213b9b3dd78e98c20b9e428173a3354358994ef01147f347143041ecd36999f",
    "34.0.0-hu-characters.json": "fc244b2bb66ba2bc723104e00d23dd4bc393c8cb1f9783daabbd12538cdaa946",
    "34.0.0-hu-numbers.json": "1cadd63114970550b19cee37c33ed5f6286621be2c7bee0d0f4db3557c1e601e",
    "34.0.0-is-characters.json": "195e8e9dc6d23a9b9999092a33c28f5995c061d63409057356774c358e8afe41",
    "34.0.0-is-numbers.json": "40fc81d6244426169496c5d9d6960468e7f0f814116e9eab47a9fa1a39c4ad69",
    "34.0.0-it-characters.json": "1ccbe9c3e5f4dbbf136f5cf6683069529e7b3e9a2aa23b7f8a754a18818a8f81",
    "34.0.0-it-numbers.json": "db8b2ba97e316c659db474f162c1d6a7809ff56bdbd0d895bd43ccfb75dbc227",
    "34.0.0-kk-characters.json": "4958decc1bb2bab5a1bfe15d477cb7a2dc1235adc430112ea80549ca877891fd",
    "34.0.0-kk-numbers.json": "aa8bbfb5046480a13e1fd14250b1374b9301ecfb6a6edec1f89c438b85994c52",
    "34.0.0-lt-characters.json": "c493ee22588391d053c9835d27cd28d2a184e2337b75b467db0844924feaaeaa",
    "34.0.0-lt-numbers.json": "9a91613652e71ef66ee2fa2aba31c6a1665060579cc8b8cfdc4c02af281fc144",
    "34.0.0-lv-characters.json": "73049b1e24791165f17f05a09c7a8f1c3e029df60e3b1f0fc8483fec672691a1",
    "34.0.0-lv-numbers.json": "0265d89c8bcac26711b3470cad7b90b4618a1aeabefc28a3b29e439f49fc3a15",
    "34.0.0-mk-characters.json": "c98f69ed1fbab72380bba165207719138552eef9cd368e47a3c529215d1e24d1",
    "34.0.0-mk-numbers.json": "1a235c52585646e395a649e2a2bdaf1a80c65c6362bb7210eeb2ce72d486474e",
    "34.0.0-nb-characters.json": "9f6f2cf4e33bb8bf25a47fe6f1394827c2b88c2bf2a2bf0c71877daee9d0b7ec",
    "34.0.0-nb-numbers.json": "8a03fb7690586169b33b3083cacfa320ff69f096da88ef91b7a77e9904c3b88a",
    "34.0.0-nl-characters.json": "2ad559d14c540ef088d0718493fb0452f493ef5e385a715e9d2991d4f7d3d165",
    "34.0.0-nl-numbers.json": "0a887bb3d758010512fe0107c45e5cde50a6a4ca8a7a2bf4018106c98ba20ffc",
    "34.0.0-numberingSystems.json": "840b342a5d890e7fb1b574cb9735935b551534aef23a0defc8c8b5c530cceade",
    "34.0.0-pl-characters.json": "052e2eff1598291d87542edf55317b9d177b5fa3e49f2beb0275e2f80234e87a",
    "34.0.0-pl-numbers.json": "68eb1eb5ccfdf3db691442480ac47f794987f0a6f827e47e234a7883677b361d",
    "34.0.0-pt-characters.json": "130d003fc510b9b08ff9790410465fdc2c5f325e6ae0ff250241bafff14cc2f6",
    "34.0.0-pt-numbers.json": "6d2e22c8b91ebbcd03471d21c9a48adec37d25d69f97bb52f5161be901766e8f",
    "34.0.0-ro-characters.json": "7bc2a353dc7afc384038499f4a06ea6fe3fd32a1c017fa11f3b8f321a5249a72",
    "34.0.0-ro-numbers.json": "2a65a53b18cabecdd08d2a54d4e386dac695c921a0f495b820a554fe7958a41f",
    "34.0.0-ru-characters.json": "ab5932fc5a66588cc26784f0b377424acb47b5d7095c772f7900826053502ec2",
    "34.0.0-ru-numbers.json": "61e9a6ec2a82ef76f0718cb34d0fa49da1ec09564ab8c5463376449eb2f7a257",
    "34.0.0-sk-characters.json": "786a7acf2e840f73ec3e88d21ce15e87d5a5acf20fb957cfb4b508ca12c2b0a5",
    "34.0.0-sk-numbers.json": "929a655e0429bb3142a724bf99a5074c019532707bef7d3b86d1ab6368a85907",
    "34.0.0-sl-characters.json": "b2dad72864a7db884b5fa8f14cff9dc3baddbb4ff481daf864e5a4203392daf2",
    "34.0.0-sl-numbers.json": "0308bed5726fcfb0434adc81bc06cb4f62dfc100098222cd4e4006a79ea85536",
    "34.0.0-sq-characters.json": "4da4654e8b08f091056107ca78ff8bfcfe34c62634ea5b467ea4df7d04003394",
    "34.0.0-sq-numbers.json": "19bdc1ea136dd2ed8d51cdaa8d0947eb843f8eefb67aa71d37a8218880d19159",
    "34.0.0-sr-characters.json": "c2954e690ed52c0a1dd972621d378ec1c0f318ba8a123d989fac20139e41152c",
    "34.0.0-sr-numbers.json": "a99aaeddca36a51aac34764166c22969687966c69b9013cf23a4ab2b0a351e09",
    "34.0.0-sv-characters.json": "302089fdd6d59c275b01a2dd4f0500e0863d5de6a14557bb2a0f93e3074be0c0",
    "34.0.0-sv-numbers.json": "b4f743e3f4dee1677b71c64fde1f54529136f07ba2e64037afbd52e23d950ccb",
    "34.0.0-tr-characters.json": "b0de6babbca657cb073de1aa5550fbee8760c82ad92f6996c8d1c17ea9e0b770",
    "34.0.0-tr-numbers.json": "83f72b63614ed3a87ceb1b9c4106d6b1cc4a7ace578db88cc2b6638d0d9be7de",
    "34.0.0-uk-characters.json": "606e6432f4e3861ffcc345b3483018af9684d1f866eed8c479158d659fd5e8fc",
    "34.0.0-uk-numbers.json": "6892a0f8f3366a780de9d61df463273dc22c4ff9ade18b69dc1cc6b6773c7b7e",
    "Scripts-16.0.0.txt": "9e88f0a677df47311106340be8ede2ecdacd9c1c931831218d2be6d5508e0039",
}


def fetch(url, name):
    p = os.path.join(CACHE, name)
    if not os.path.exists(p):
        with urllib.request.urlopen(url) as r:
            data = r.read()
        with open(p, "wb") as f:
            f.write(data)
    with open(p, "rb") as f:
        data = f.read()
    got = hashlib.sha256(data).hexdigest()
    want = PINNED.get(name)
    if got != want:
        sys.exit(f"{name}: SHA-256 {got}, pinned {want}")
    return data


def unicode_set(s):
    """Code points of a CLDR exemplar UnicodeSet; a string gives each of its characters."""
    # cldr-json escapes the backslashes of the UnicodeSet once more.
    s = s.strip().replace("\\\\", "\\")
    assert s[0] == "[" and s[-1] == "]", s
    s = s[1:-1]
    cps = set()

    def read_char(i):
        if s[i] == "\\":
            n = s[i + 1]
            if n == "u":
                return int(s[i + 2:i + 6], 16), i + 6
            if n == "U":
                return int(s[i + 2:i + 10], 16), i + 10
            if n == "x" and s[i + 2] == "{":
                e = s.index("}", i)
                return int(s[i + 3:e], 16), e + 1
            return ord(n), i + 2
        return ord(s[i]), i + 1

    i, prev, pending = 0, None, False
    while i < len(s):
        c = s[i]
        if c.isspace():
            i += 1
            continue
        if c == "{":
            e = s.index("}", i)
            j = i + 1
            while j < e:
                cp, j = read_char(j)
                cps.add(cp)
            i, prev = e + 1, None
            continue
        if c == "-" and prev is not None:
            pending = True
            i += 1
            continue
        cp, i = read_char(i)
        if pending:
            cps.update(range(prev, cp + 1))
            pending, prev = False, None
        else:
            cps.add(cp)
            prev = cp
    return cps


def cldr(version, lang):
    loc = {"no": "nb"}.get(lang, lang)
    base = "https://cdn.jsdelivr.net/npm"
    ch = json.loads(fetch(f"{base}/cldr-misc-full@{version}/main/{loc}/characters.json", f"{version}-{loc}-characters.json"))
    nu = json.loads(fetch(f"{base}/cldr-numbers-full@{version}/main/{loc}/numbers.json", f"{version}-{loc}-numbers.json"))
    ns = json.loads(fetch(f"{base}/cldr-core@{version}/supplemental/numberingSystems.json", f"{version}-numberingSystems.json"))
    ns = ns["supplemental"]["numberingSystems"]
    c = ch["main"][loc]["characters"]
    main = unicode_set(c["exemplarCharacters"])
    upper = {ord(u) for cp in main for u in chr(cp).upper()}
    punct = unicode_set(c["punctuation"])
    n = nu["main"][loc]["numbers"]
    systems = {n["defaultNumberingSystem"]} | set(n.get("otherNumberingSystems", {}).values())
    syms = set()
    for k, v in n.items():
        if k.startswith("symbols-numberSystem-"):
            systems.add(k[len("symbols-numberSystem-"):])
            for x in v.values():
                syms |= {ord(ch) for ch in x}
    digits = set()
    for name in systems:
        d = ns.get(name, {}).get("_digits")
        if d:
            digits |= {ord(ch) for ch in d}
    return merge([(x, x) for x in main | upper | punct | syms | digits])


def scripts(version):
    data = fetch(f"https://www.unicode.org/Public/{version}/ucd/Scripts.txt", f"Scripts-{version}.txt").decode()
    want = {"Latin", "Greek", "Cyrillic", "Hebrew", "Common"}
    out = []
    for line in data.splitlines():
        line = line.split("#")[0].strip()
        if not line:
            continue
        rng, sc = [x.strip() for x in line.split(";")]
        if sc not in want:
            continue
        a, _, b = rng.partition("..")
        out.append((int(a, 16), int(b or a, 16)))
    return merge(out)


def rs(r):
    return "&[" + ", ".join(f"(0x{a:04X}, 0x{b:04X})" for a, b in r) + "]"


t10, rows10 = tables("ttml-imsc1.0.html")
t11, rows11 = tables("ttml-imsc1.1.html")
print("table1 same:", merge(t10) == merge(t11), file=sys.stderr)
print("table2 same:", [(l, merge(r)) for l, r in rows10] == [(l, merge(r)) for l, r in rows11], file=sys.stderr)
print("table1:", merge(t10), file=sys.stderr)
for l, r in rows10:
    print(l, merge(r), file=sys.stderr)

lines = []
w = lines.append
w("//! Character data for the IMSC rules: the code points of the character sets")
w("//! of IMSC 1.0 and 1.1 Annex B, and the Unicode scripts the Hypothetical")
w("//! Render Model reads.")
w("//!")
w("//! Generated by scripts/gen-imsc-charsets.py; do not edit by hand.")
w("//!")
w("//! Derived from Unicode data (CLDR and the Unicode Character Database),")
w("//! Copyright Unicode, Inc., under the Unicode License v3; see")
w("//! crates/imferno-core/LICENSE-UNICODE.")
w("//!")
w("//! Sources: the code points of Table 1 and Table 2 of Annex B of each")
w("//! edition; for each language Table 2 lists,")
w("//! the CLDR main exemplar characters (with their uppercase), punctuation")
w("//! exemplar characters, and the digits and number symbols of its numbering")
w("//! systems, from CLDR 29 for IMSC 1.0 and CLDR 34 for IMSC 1.1 (the")
w("//! releases current when each became a Recommendation; both cite CLDR")
w("//! undated), with \"no\" read as CLDR \"nb\"; and the Latin, Greek, Cyrillic,")
w(f"//! Hebrew and Common ranges of Unicode {UNICODE_VERSION} Scripts.txt for both")
w("//! editions (both cite Unicode undated, as its latest version; this is the")
w("//! release current when the data was generated, not the one current at")
w("//! either Recommendation). A character of a CLDR sequence counts on its own.")
w("//! Each set is a sorted list of inclusive code point ranges that do not")
w("//! touch.")
w("")
w("/// Inclusive code point ranges, sorted and not touching.")
w("pub(crate) type Ranges = &'static [(u32, u32)];")
w("")
for ed, t1, rows, ver in (("1_0", merge(t10), rows10, "29.0.0"), ("1_1", merge(t11), rows11, "34.0.0")):
    label = ed.replace("_", ".")
    w(f"/// Annex B Table 1 of IMSC {label}.")
    w("#[rustfmt::skip]")
    w(f"pub(crate) static TABLE_1_{ed}: Ranges = {rs(t1)};")
    w("")
    w(f"/// Annex B Table 2 of IMSC {label}: primary language subtags and their")
    w("/// supplementary characters.")
    w("#[rustfmt::skip]")
    w(f"pub(crate) static TABLE_2_{ed}: &[(&[&str], Ranges)] = &[")
    for langs, r in rows:
        w("    (&[" + ", ".join(f'"{l}"' for l in langs) + f"], {rs(merge(r))}),")
    w("];")
    w("")
    w(f"/// The CLDR {ver.split('.')[0]} characters of each language Table 2 of IMSC {label} lists.")
    w("#[rustfmt::skip]")
    w(f"pub(crate) static CLDR_{ed}: &[(&str, Ranges)] = &[")
    for l in sorted({l for ls, _ in rows for l in ls}):
        w(f'    ("{l}", {rs(cldr(ver, l))}),')
    w("];")
    w("")
w("/// Characters whose Unicode Script property is Latin, Greek, Cyrillic,")
w("/// Hebrew or Common.")
w("#[rustfmt::skip]")
w(f"pub(crate) static FAST_SCRIPTS: Ranges = {rs(scripts(UNICODE_VERSION))};")
with open(OUT, "w") as f:
    f.write("\n".join(lines) + "\n")
