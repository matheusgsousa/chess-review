import { useEffect, useState } from "react";
import { errorMessage } from "../../lib/format";
import { Icon, type IconName } from "../ui/Icon";

interface ReviewControlsProps {
  atStart: boolean;
  atEnd: boolean;
  onFirst: () => void;
  onPrevious: () => void;
  onNext: () => void;
  onLast: () => void;
  onFlip: () => void;
  pgn: string;
}

const COPIED_MS = 1500;

export function ReviewControls(props: ReviewControlsProps) {
  const { atStart, atEnd, onFirst, onPrevious, onNext, onLast, onFlip, pgn } = props;
  const [copied, setCopied] = useState(false);
  const [copyError, setCopyError] = useState<string | null>(null);

  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), COPIED_MS);
    return () => clearTimeout(timer);
  }, [copied]);

  async function handleCopy() {
    setCopyError(null);
    try {
      await navigator.clipboard.writeText(pgn);
      setCopied(true);
    } catch (err) {
      setCopied(false);
      setCopyError(`Não foi possível copiar o PGN: ${errorMessage(err)}`);
    }
  }

  // aria-disabled, e não disabled: o botão focado não pode perder o foco do teclado.
  const button = (icon: IconName, label: string, action: () => void, disabled = false) => (
    <button
      type="button"
      className={`icon-btn${icon === "next" ? " icon-btn--primary" : ""}`}
      aria-label={label}
      title={label}
      aria-disabled={disabled}
      onClick={disabled ? undefined : action}
    >
      <Icon name={icon} />
    </button>
  );

  return (
    <>
      <div className="review-controls">
        {button("first", "Início (Home)", onFirst, atStart)}
        {button("previous", "Lance anterior (←)", onPrevious, atStart)}
        {button("next", "Próximo lance (→)", onNext, atEnd)}
        {button("last", "Fim (End)", onLast, atEnd)}
        {button("flip", "Inverter tabuleiro (F)", onFlip)}
        <button
          type="button"
          className={`icon-btn icon-btn--text${copied ? " icon-btn--done" : ""}`}
          aria-label="Copiar PGN"
          title="Copiar PGN"
          onClick={() => void handleCopy()}
        >
          <Icon name="copy" size={16} />
          <span>{copied ? "Copiado" : "PGN"}</span>
        </button>
      </div>
      {copied && (
        <span role="status" className="sr-only">
          PGN copiado
        </span>
      )}
      {copyError && (
        <p role="alert" className="review-panel__error">
          {copyError}
        </p>
      )}
    </>
  );
}
