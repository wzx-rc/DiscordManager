import type { PermKey, PermissionMatrix, PermState } from "../data";

export const PERM_COLUMNS: { key: PermKey; label: string }[] = [
  { key: "view", label: "See" },
  { key: "send", label: "Post" },
  { key: "mentionEveryone", label: "Ping all" },
  { key: "embedLinks", label: "Links" },
  { key: "attachFiles", label: "Files" },
  { key: "manageMessages", label: "Moderate" },
];

function Cell({ state, risky, bot }: { state: PermState; risky: boolean; bot: boolean }) {
  if (state === "allow" && risky) return <span className="pill r" title="Allowed, but risky for this role">Allow · risk</span>;
  if (state === "allow") return <span className={bot ? "pill y" : "pill o"}>Allow</span>;
  if (state === "deny") return <span className="pill d">Deny</span>;
  return <span className="mu">Inherit</span>;
}

export function riskyCount(m?: PermissionMatrix) {
  return m?.rows.reduce((n, r) => n + r.risky.length, 0) ?? 0;
}

export function PermTable({ matrix }: { matrix: PermissionMatrix }) {
  return (
    <div className="t-wrap">
      <table className="t">
        <thead>
          <tr>
            <th scope="col" style={{ width: "22%" }}>
              Role
            </th>
            {PERM_COLUMNS.map((c) => (
              <th scope="col" key={c.key} style={{ width: "13%" }}>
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
                  <Cell state={r.perms[c.key]} risky={r.risky.includes(c.key)} bot={/bot|staff|admin/i.test(r.roleName)} />
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
