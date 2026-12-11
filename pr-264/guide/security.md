> For AI agents: the complete documentation index is available at /imferno/pr-264/llms.txt, the full documentation bundle is available at /imferno/pr-264/llms-full.txt.

# Security

imferno treats every package as untrusted input and reads only files inside the package.

## Untrusted packages

imferno reads only what the Asset Map maps inside the package root (the directory of `ASSETMAP.xml`).

- A Path that is absolute, or whose `..` leaves the root, is reported as `IMFERNO/PathTraversal` and not read.
- A Path through a symbolic link that stays inside the root is followed and reported as the ST 429-9 A.2 `SymbolicLink` warning. A link whose target leaves the root, or cannot be resolved, is never followed: it is reported once, as `PathTraversal`, and the asset is not read.
- For every file the Asset Map locates, containment is checked again just before the file is opened: the Packing List, CPL, OPL and SCM documents, the size and manifest pass, the hash-progress total, both hashers, and MXF parsing. A directory or link swapped after loading is not followed out of the package; such a file is reported as an `IMFERNO/IoError`. An MXF track file is opened once, and the essence, RegXML and header parsers all read that open handle, never the path again.
- The top-level XML files of the package directory (read when it is loaded, such as `ASSETMAP.xml` and `VOLINDEX.xml`) are not containment-checked by path. Instead, a symbolic link is skipped when the directory is listed, and the read itself refuses a symbolic link (`O_NOFOLLOW` on unix; elsewhere the path is checked just before the open). A file swapped for a link between the listing and the read is not followed.
- Only regular files are opened. A FIFO, device or directory at an asset's path is reported as an `IMFERNO/IoError` ("not a regular file") and not read, so it cannot block or stall validation.
- An XML document is read up to 64 MiB, a limit that also holds while reading; a larger file is not treated as XML. The RegXML built from one MXF file's header metadata is capped at 64 MiB too; a larger conversion stops and is reported as `IMFERNO/RegXmlConversionFailed`.

## Residual risk

Containment is checked by path just before the open, not enforced by the open itself, so a link swapped in the short window between the check and the open is not caught. A hard link to a file outside the package cannot be detected by any path check.

Validate packages from untrusted sources in a directory that other users cannot write to.

## Signatures

A verified signature shows that a document has not changed since it was signed. It does not show that the signer is trusted; see [What is not checked](/imferno/pr-264/guide/validation.md#what-is-not-checked).
