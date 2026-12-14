# Code Signing (Windows)

Windows may show SmartScreen warnings for unsigned executables. To distribute a trusted build, sign the release executable with a code-signing certificate.

## Building

```bash
cargo build --release
```

The binary is located at `target/release/ytmusic-discord-rpc.exe`.

## Signing with signtool

`signtool.exe` is part of the Windows SDK.

```powershell
signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 `
  /f "C:\path\to\cert.pfx" /p "<password>" `
  "target\release\ytmusic-discord-rpc.exe"
```

For EV/HSM-backed certificates, use the provider-specific `signtool` options supplied by your certificate authority.

## Verification

```powershell
signtool verify /pa /v "target\release\ytmusic-discord-rpc.exe"
```

or:

```powershell
Get-AuthenticodeSignature "target\release\ytmusic-discord-rpc.exe"
```

## Notes

- Use an EV (Extended Validation) code-signing certificate for the fastest SmartScreen reputation.
- Always timestamp signatures so they remain valid after the certificate expires.
- Sign all distributed executables/installers.
- Never commit certificate files or passwords to the repository; use CI secret variables.
