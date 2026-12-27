# Security

## Reporting a problem

Please do not open a public issue. Use **Security → Report a vulnerability** on this repository.

## Supported versions

Only the newest version.

## What to know

- The engine reads plans as untrusted text. Its limits are tested with random input.
- Sound files are read as untrusted too, and tests damage them at random. A plan can name any file, so a program that takes plans from others has to decide which files may be read.
- `cargo deny` checks every dependency for known problems, licences and origin.
