# imferno

SMPTE ST 2067 IMF validator. Command-line tool for parsing and validating IMF packages.

Part of the [`imferno`](https://github.com/jpwesselink/imferno) ecosystem.

## Install

```bash
# Via Cargo
cargo install imferno

# Via npm (prebuilt binaries)
npm install -g imferno
```

## Usage

```bash
# Validate an IMF package — accepts a local path, a file:// URI, or an
# s3://bucket/prefix/ URI
imferno validate ./my-imp
imferno validate file:///abs/path/to/my-imp
imferno validate s3://my-bucket/path/to/imp/

# Validate with JSON output
imferno validate ./my-imp --format json

# Skip hash verification (hashes are verified by default)
imferno validate ./my-imp --skip-hashes

# Override rule severity inline
imferno validate ./my-imp --rule SegmentDuration=off --rule FileNotFound=critical

# Use a custom rules config
imferno validate ./my-imp --rules-config rules.json

# Validate one document on its own; its type is told from its root element
imferno validate ./my-imp/CPL_def.xml
# ... or named: package | assetmap | pkl | cpl | volindex | opl | scm
imferno validate ./my-imp/CPL_def.xml --as cpl
```

A single document gets its schema and its own rules checked, not the checks
that need the rest of the package. The report says so
(`IMFERNO:Package/PackageChecksNotRun`) and is not fully validated. Without
`--as`, a file of no known type exits 2; with `--as`, the file is validated
as that type, and a root element of another type is reported
(`IMFERNO:Package/DocumentTypeMismatch`).

The npm-distributed CLI ships with S3 support enabled — no extra build flags
needed. `cargo install imferno` defaults to FS-only; pass
`--features aws-s3` to include the S3 backend.

The S3 backend uses the default AWS credential chain (env vars, profile, or
EC2 / ECS / EKS IMDS). Only XML manifest files are fetched over the
network — MXF essence files are not downloaded.

## License

MIT
