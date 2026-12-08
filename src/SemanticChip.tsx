import { semanticLabel, semanticTitle, useSemanticStatus } from "./useSemanticStatus";

/** Small pill that says whether results include AI meaning search. */
export default function SemanticChip() {
  const status = useSemanticStatus();
  return (
    <span className={`semantic-chip is-${status.state}`} title={semanticTitle(status)} role="status">
      <span className="semantic-dot" aria-hidden />
      {semanticLabel[status.state]}
    </span>
  );
}
