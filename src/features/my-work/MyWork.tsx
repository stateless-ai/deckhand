import type { ReactNode } from "react";
import { formatWait } from "../../lib/format";
import type { Trouble, WorkRow as WorkRowData } from "../../lib/my-work";
import type { Session } from "../../lib/session";
import { useNow } from "../../lib/use-now";
import { troubleText } from "./trouble";
import { useWork, type WorkState } from "./use-work";
import { WorkRow } from "./WorkRow";

function Age({ at }: { at: number }) {
  return <>{useNow((now) => formatWait(now - at))}</>;
}

function TroubleNote({
  trouble,
  listFrom,
}: {
  trouble: Trouble;
  /** When the list that is still shown arrived. */
  listFrom: number | null;
}) {
  const { text, command } = troubleText(trouble);
  return (
    <div role="status" className="py-2 text-small">
      <p className="break-words text-error">{text}</p>
      {command !== null && (
        <p className="mt-1">
          Run this in a terminal, then refresh:{" "}
          <code className="rounded-card bg-raised px-1 py-0.5 select-all">
            {command}
          </code>
        </p>
      )}
      {listFrom !== null && (
        <p className="mt-1 text-ink-soft">
          Showing the list from <Age at={listFrom} /> ago.
        </p>
      )}
    </div>
  );
}

function byRepo(rows: readonly WorkRowData[]): [string, WorkRowData[]][] {
  const repos = new Map<string, WorkRowData[]>();
  for (const row of rows) {
    const known = repos.get(row.repo);
    if (known) known.push(row);
    else repos.set(row.repo, [row]);
  }
  return [...repos];
}

function Group({
  name,
  nothing,
  state: { work, at, trouble, loading },
  children,
}: {
  name: string;
  /** Said when the list is empty. */
  nothing: string;
  state: WorkState;
  children: (rows: readonly WorkRowData[]) => ReactNode;
}) {
  return (
    <section aria-label={name} className="mt-3 first:mt-0">
      <h3 className="flex gap-2 text-body font-semibold">
        {name}
        {work !== null && (
          <span className="font-normal text-ink-soft">
            {work.rows.length}
            {work.more && "+"}
          </span>
        )}
      </h3>
      {trouble !== null && (
        <TroubleNote trouble={trouble} listFrom={work === null ? null : at} />
      )}
      {work === null && trouble === null && loading && (
        <p className="py-2 text-small text-ink-soft">Loading…</p>
      )}
      {work !== null && work.rows.length > 0 && children(work.rows)}
      {work !== null && work.rows.length === 0 && trouble === null && (
        <p className="py-2 text-small text-ink-soft">{nothing}</p>
      )}
    </section>
  );
}

/** A trouble that stops all lists alike, so it is said once. */
function sharedTrouble(states: readonly WorkState[]): Trouble | null {
  const first = states[0]?.trouble ?? null;
  const stopsAll =
    first?.kind === "missing" ||
    first?.kind === "signed_out" ||
    first?.kind === "settings";
  const isShared = states.every(({ trouble }) => trouble?.kind === first?.kind);
  return stopsAll && isShared ? first : null;
}

/** What waits for the user on GitHub. */
export function MyWork({
  sessions,
  onClose,
  onGoToAgent,
  onStarted,
}: {
  sessions: readonly Session[];
  onClose: () => void;
  onGoToAgent: (id: string) => void;
  /** An agent was started from here. */
  onStarted: (agent: string) => void;
}) {
  const mine = useWork("mine");
  const reviews = useWork("reviews");
  const issues = useWork("issues");
  const all = [mine, reviews, issues];
  const shared = sharedTrouble(all);
  const loading = all.some((state) => state.loading);

  function rows(list: readonly WorkRowData[]) {
    return (
      <ul>
        {list.map((row) => {
          const agent = sessions.find(
            ({ pullRequest, issue }) =>
              pullRequest?.url === row.url || issue?.url === row.url,
          );
          return (
            <WorkRow
              key={row.url}
              row={row}
              agentId={agent?.id ?? null}
              onGoToAgent={(id) => {
                onClose();
                onGoToAgent(id);
              }}
              onStarted={onStarted}
            />
          );
        })}
      </ul>
    );
  }

  return (
    <section
      aria-label="My work"
      className="flex w-[30rem] max-w-full flex-col rounded-card border border-line bg-card shadow-xl"
    >
      <div className="flex items-center gap-2 border-b border-line px-3 py-2">
        <h2 className="text-title font-medium">My work</h2>
        <button
          type="button"
          aria-disabled={loading}
          onClick={() => {
            for (const { refresh } of all) refresh();
          }}
          className="ml-auto rounded-card border border-line px-2 py-0.5 text-small text-ink"
        >
          {loading ? "Refreshing…" : "Refresh"}
        </button>
        <button
          type="button"
          aria-label="Close My work"
          onClick={onClose}
          className="rounded-card px-1 text-body text-ink-soft"
        >
          ×
        </button>
      </div>
      <div className="min-h-0 overflow-y-auto px-3 py-2">
        {shared !== null ? (
          <TroubleNote trouble={shared} listFrom={null} />
        ) : (
          <>
            <Group
              name="My open pull requests"
              nothing="No open pull requests"
              state={mine}
            >
              {rows}
            </Group>
            <Group
              name="Waiting for my review"
              nothing="No reviews waiting"
              state={reviews}
            >
              {rows}
            </Group>
            <Group
              name="Issues assigned to me"
              nothing="No issues assigned to you"
              state={issues}
            >
              {(list) =>
                byRepo(list).map(([repo, some]) => (
                  <section key={repo} aria-label={repo}>
                    <h4 className="mt-2 pb-1 text-small text-ink-soft">
                      {repo}
                    </h4>
                    {rows(some)}
                  </section>
                ))
              }
            </Group>
          </>
        )}
      </div>
    </section>
  );
}
