import { needsSetup, semanticLabel, semanticTitle, useSemanticStatus, type SemanticStatus } from "./useSemanticStatus";

/** Pill that says whether results include AI meaning search. Clickable when there is something to do. */
export function SemanticPill({ status, onClick }: { status: SemanticStatus; onClick?: () => void }) {
  const actionable = onClick && (needsSetup(status) || status.state === "unavailable" || status.state === "loading");
  const className = `semantic-chip is-${status.state}${needsSetup(status) ? " is-setup" : ""}`;
  const body = (
    <>
      <span className="semantic-dot" aria-hidden />
      {semanticLabel(status)}
    </>
  );
  return actionable ? (
    <button type="button" className={className} title={semanticTitle(status)} onClick={onClick}>
      {body}
    </button>
  ) : (
    <span className={className} title={semanticTitle(status)} role="status">
      {body}
    </span>
  );
}

/** Self-contained pill for windows that do not share the dashboard's status. */
export default function SemanticChip() {
  const status = useSemanticStatus();
  return <SemanticPill status={status} />;
}
