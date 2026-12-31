import { useCallback, useEffect, useState } from "react";
import { api } from "../lib/api";
import { getCached, timedFetch } from "../lib/cache";
import type { UserSession } from "../types";
import { Button } from "../components/Button";
import { Chip } from "../components/Chip";
import { Panel } from "../components/Panel";
import { ViewHead } from "../components/ViewHead";

type Props = { notify: (m: string) => void };

export default function UsersView({ notify }: Props) {
  const [sessions, setSessions] = useState<UserSession[]>(() => getCached("user-sessions") ?? []);
  const [locals, setLocals] = useState<string[]>(() => getCached("local-users") ?? []);
  const [latencyMs, setLatencyMs] = useState<number | null>(null);

  const load = useCallback(async () => {
    const t0 = performance.now();
    try {
      const [sRes, uRes] = await Promise.all([
        timedFetch("user-sessions", () => api.userSessions()),
        timedFetch("local-users", () => api.localUsers()),
      ]);
      setSessions(sRes.data);
      setLocals(uRes.data);
      setLatencyMs(Math.max(0.1, performance.now() - t0));
    } catch (e) {
      notify(String(e));
    }
  }, [notify]);

  useEffect(() => {
    void load();
  }, [load]);

  return (
    <div className="view">
      <ViewHead title="Users & Sessions" subtitle="Interactive logon sessions and local Windows accounts.">
        {latencyMs != null && <Chip tone="safe">{latencyMs.toFixed(1)} ms</Chip>}
        <Button onClick={load}>Refresh</Button>
        <Button onClick={() => api.runControl("settings-accounts").then(notify).catch((e) => notify(String(e)))}>
          Accounts settings
        </Button>
      </ViewHead>

      <div className="split">
        <Panel title="Active sessions" extra={<Chip>{sessions.length}</Chip>}>
          <div className="table-wrap">
            <table className="data">
              <thead>
                <tr>
                  <th>User</th>
                  <th>Session</th>
                  <th>ID</th>
                  <th>State</th>
                  <th>Idle</th>
                  <th>Logon</th>
                </tr>
              </thead>
              <tbody>
                {sessions.map((s) => (
                  <tr key={`${s.username}-${s.id}`}>
                    <td style={{ fontWeight: 500 }}>{s.username}</td>
                    <td>{s.sessionName}</td>
                    <td className="mono">{s.id}</td>
                    <td>
                      <Chip tone={/active/i.test(s.state) ? "safe" : "default"}>{s.state}</Chip>
                    </td>
                    <td className="mono">{s.idleTime}</td>
                    <td className="mono">{s.logonTime}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            {!sessions.length && <div className="empty">No active sessions reported.</div>}
          </div>
        </Panel>
        <Panel title="Local accounts" extra={<Chip>{locals.length}</Chip>}>
          <div className="table-wrap">
            <table className="data">
              <thead>
                <tr>
                  <th>Account</th>
                </tr>
              </thead>
              <tbody>
                {locals.map((u) => (
                  <tr key={u}>
                    <td style={{ fontWeight: 500 }}>{u}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            {!locals.length && <div className="empty">No local accounts reported.</div>}
          </div>
        </Panel>
      </div>
    </div>
  );
}
