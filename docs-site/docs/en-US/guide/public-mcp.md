# Public MCP and external automation

Public MCP lets Codex, Claude Desktop, Claude Code, and compatible clients call the currently running Optinel. It is not a fixed cloud API: discovery uses a dynamic loopback port and a user-only token, while live tools and schemas come from the local app.

## Choose a server mode

Temporary mode is appropriate for short-lived use; clients should not expect it to remain available after the task or app ends. Persistent mode supports clients that need continuing local discovery. Both should remain loopback-only and use the protected per-user discovery information.

Do not expose discovery files, tokens, or ports to the public network. Changing mode, restarting the current app, or changing Tool Exposure may restart the endpoint, requiring MCP and ACP clients to reconnect.

## Set permissions and Tool Exposure

Safe, Confirm, and Auto profiles control approval behavior. Begin with Safe or Confirm, and use Auto only when the task, target, and tools are tightly controlled. These profiles do not replace database or server authorization.

Tool Exposure independently controls Terminal, SSH Exec, visible terminal, Connections, SFTP, Redis, MongoDB, Database, and internal functions. Enable only the groups needed for the current client, then turn them off afterward.

## Install client prerequisites

The bridge requires Node.js 20+ and working `npx`. Verify the version, then copy the generated configuration for Codex, Claude Desktop, Claude Code, or a generic MCP JSON client from the current app's Settings. Follow each client's path and restart instructions.

Optinel can also install or update its Skill for Codex and Agents. Install `@navop/cli` globally before using the Skill; an AI Agent then uses `npx -y @navop/cli@latest ... --json` to discover and operate databases, SSH sessions, terminals, files, connections, and workspaces owned by Optinel. The Skill does not place a static copy of every tool in the prompt; it teaches the Agent to inspect status, commands, and live schemas only when needed.

## Why use the Optinel Skill

When Optinel is registered as a native MCP server, a client may send many enabled tool names, descriptions, and JSON schemas to the model on every turn. As the catalog grows, those repeated definitions consume context and Tokens. The Optinel Skill gives an AI Agent a compact workflow and runs `optinel` status, domain, or `tool schema/call` commands only when the task requires them.

```bash
npm install -g @navop/cli@latest
npx -y @navop/cli@latest skill install --target codex --scope user
npx -y @navop/cli@latest status --json
npx -y @navop/cli@latest db query --help
npx -y @navop/cli@latest tool schema <tool-name> --json
npx -y @navop/cli@latest tool call <tool-name> --arguments '<json-object>' --json
```

Representative read-only operations are shown below. Replace placeholders with connection or session ids returned by the running app, and inspect `--help` or the live schema before execution:

```bash
npx -y @navop/cli@latest connections list --json
npx -y @navop/cli@latest connections sessions --json
npx -y @navop/cli@latest ssh exec --target <ssh-session-id> --command 'uname -a' --json
npx -y @navop/cli@latest sftp list --connection <ssh-connection-id-or-name> --path /var/log --json
npx -y @navop/cli@latest redis get --connection-id <redis-connection-id-or-name> --key app:status --json
npx -y @navop/cli@latest mongo find --connection-id <mongo-session-id> --database app --collection users --filter '{"active":true}' --limit 20 --json
npx -y @navop/cli@latest db query --connection <database-connection-id-or-name> --sql 'SELECT 1' --json
npx -y @navop/cli@latest terminal read --target <terminal-session-id> --lines 80 --json
```

This is useful for terminal-capable Agents such as Codex: they can discover current Optinel resources and operations on demand without pre-registering the complete Optinel catalog in every model turn. It can reduce repeated context and token overhead, although the exact savings depend on how the client injects MCP tool definitions and how many groups are enabled.

The Skill does not completely remove MCP from the transport. The `@navop/cli` CLI still connects internally to the app's authenticated loopback Public MCP endpoint, and the app remains responsible for Tool Exposure, resource ids, permissions, approvals, sessions, results, and auditing. The Skill changes the Agent-side interaction from “carry every tool each turn” to “discover and call through terminal commands on demand.”

## Use @navop/cli

`@navop/cli` provides `status`, `tools`, `schema`, `call`, and resource-oriented domain commands. The separate `@navop/mcp` package only runs the stdio bridge for compatible MCP clients.

Run `npx -y @navop/cli@latest ...` only after checking the package source. Always obtain resource IDs and argument definitions from the current tools/schema output. Never guess IDs, reuse IDs from another device, or attempt to bypass approval.

Check or update the resolved CLI when needed:

```bash
npm view @navop/cli version
npx -y @navop/cli@latest --version
```

Run `npm install -g @navop/cli@latest` before using the Skill, and `npm update -g @navop/cli` to update it. Native MCP clients should use `npx -y @navop/mcp@latest` as their stdio bridge.

## Approve and troubleshoot

The approval window shows the requesting client, operation, resource, and parameters. Reject unexpected requests and correct the client instead of globally weakening permissions. ACP authorization does not automatically approve Public MCP.

For failures, check that the current app is running, server mode, Node.js, client configuration, discovery permissions, Tool Exposure, and live schema. Reconnect after endpoint changes. Redact tokens, local paths, connection names, and business parameters from logs.
