# Security Policy
- Report vulnerabilities privately via GitHub Security Advisories. Do not open public issues with exploit details.
- Approvals by default: shell, file writes, deletes, Pilot clicks and browser submit/send/buy/login ask first, showing the exact action.
- File tools sandboxed to workspace root. Skills are instructions only, cannot bypass approvals/sandbox.
- Pilot/browser never type passwords, card numbers or OTPs. CAPTCHA = stop and ask user.
- Downloads (model, runner, updates) only on explicit user click. Updates require SHA256; mismatch refused. Backup + rollback kept, never silent.
- Memory is local plain-text; secret-looking facts rejected. Data in `%APPDATA%\RoventisAgent`, no cloud account required.
