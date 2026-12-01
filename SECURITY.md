# Security

imferno reads packages from untrusted sources, so a crash, a hang, memory
or CPU use out of proportion to the input, or a read outside the package
directory on a crafted package is a security problem.

## Reporting

Report it privately through GitHub's private vulnerability reporting:
[Report a vulnerability](https://github.com/jpwesselink/imferno/security/advisories/new)
(Security tab → Advisories → Report a vulnerability). Please do not open a
public issue.

Include the imferno version, how you ran it (CLI, Rust, Node.js or WASM),
and the smallest input that shows the problem.

Fixes are released as a patch version and announced in a GitHub security
advisory.

## Supported versions

Only the latest release receives security fixes.

## Scope

See [Untrusted packages](https://github.com/jpwesselink/imferno/blob/main/docs/docs/guide/validation.md#untrusted-packages)
for what imferno does to contain a package and the risk that remains.
