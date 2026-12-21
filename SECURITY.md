# Security

- Approvals by default: shell, file writes, deletes, Pilot clicks and
  browser submit/send/buy/login actions ask first, showing the exact action.
- File tools are sandboxed to the workspace root. Skills are instructions
  only and cannot bypass approvals or the sandbox.
- Pilot/browser never type passwords, card numbers or OTPs. CAPTCHA = stop
  and ask the user.
- Downloads (model, runner, updates) happen only on explicit user click.
  Updates require SHA256 verification; mismatch is refused. Backup +
  rollback are kept.
- Memory is a local plain-text file; secret-looking facts are rejected.
- Report vulnerabilities privately to Roventis Technologies. Do not open
  public issues with exploit details.
