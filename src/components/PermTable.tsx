import type { PermKey, PermissionMatrix, PermState } from "../data";

export const PERM_COLUMNS: { key: PermKey; label: string }[] = [
  { key: "view", label: "See" },
  { key: "send", label: "Post" },
  { key: "mentionEveryone", label: "@everyone" },
  { key: "embedLinks", label: "Links" },
  { key: "attachFiles", label: "Files" },
  { key: "manageMessages", label: "Moderate" },
];

function Cell({ state, risky }: { state: PermState; risky: boolean }) {
  if (state === "allow" && risky) return <span className="p-risk" title="Allowed, but risky for this role">Allow</span>;
  if (state === "allow") return <span className="p-allow">Allow</span>;
  if (state === "deny") return <span className="p-deny">Deny</span>;
  return <span className="p-inherit" aria-label="Inherited">—</span>;
}

export function riskyCount(m?: PermissionMatrix) {
  return m?.rows.reduce((n, r) => n + r.risky.length, 0) ?? 0;
}

export function PermTable({ matrix }: { matrix: PermissionMatrix }) {
  return (
    <div className="table-wrap">
      <table className="t">
        <thead>
          <tr>
            <th scope="col">Role</th>
            {PERM_COLUMNS.map((c) => (
              <th scope="col" key={c.key}>
                {c.label}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {matrix.rows.map((r) => (
            <tr key={r.roleId}>
              <th scope="row">{r.roleName}</th>
              {PERM_COLUMNS.map((c) => (
                <td key={c.key}>
                  <Cell state={r.perms[c.key]} risky={r.risky.includes(c.key)} />
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function PermLegend() {
  return (
    <div className="row muted" style={{ gap: 16, fontSize: 11.5 }}>
      <span>
        <span className="p-allow">Allow</span> / <span className="p-deny">Deny</span> set on this channel
      </span>
      <span>
        <span className="p-inherit">—</span> inherited
      </span>
      <span>
        <span className="p-risk">Allow</span> risky for this role
      </span>
    </div>
  );
}
