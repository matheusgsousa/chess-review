import { useEffect, useRef, useState } from "react";
import {
  getDashboardStats,
  type DashboardRange,
  type DashboardStats,
} from "../api/tauri";
import { AccuracyTrend } from "../components/dashboard/AccuracyTrend";
import { KpiCard } from "../components/dashboard/KpiCard";
import { MoveDistribution } from "../components/dashboard/MoveDistribution";
import { OpeningsTable } from "../components/dashboard/OpeningsTable";
import { Segmented } from "../components/ui/Segmented";
import { useAnalysisContext } from "../lib/analysis";
import { errorMessage, formatAccuracy, formatPercent } from "../lib/format";
import { useSync } from "../lib/sync";

interface Props {
  range: DashboardRange;
  onRangeChange: (range: DashboardRange) => void;
  onOpenGame: (gameId: number) => void;
  onOpenGames: () => void;
  onOpenSettings: () => void;
}

const RANGE_OPTIONS: { value: DashboardRange; label: string }[] = [
  { value: "30d", label: "30 dias" },
  { value: "90d", label: "90 dias" },
  { value: "all", label: "Tudo" },
];

export function DashboardScreen({
  range,
  onRangeChange,
  onOpenGame,
  onOpenGames,
  onOpenSettings,
}: Props) {
  const sync = useSync();
  const analysis = useAnalysisContext();
  /** Últimos números recebidos, com o período a que pertencem. */
  const [loaded, setLoaded] = useState<{ range: DashboardRange; stats: DashboardStats } | null>(null);
  const [loading, setLoading] = useState(true);
  const [failure, setFailure] = useState<{ range: DashboardRange; message: string } | null>(null);
  const reqSeq = useRef(0);

  useEffect(() => {
    const id = ++reqSeq.current;
    setLoading(true);
    getDashboardStats(range)
      .then((data) => {
        if (id !== reqSeq.current) return;
        setLoaded({ range, stats: data });
        setFailure(null);
      })
      .catch((err) => {
        if (id !== reqSeq.current) return;
        setFailure({ range, message: `Erro ao carregar o dashboard: ${errorMessage(err)}` });
      })
      .finally(() => {
        if (id === reqSeq.current) setLoading(false);
      });
  }, [range, sync.gamesRevision, analysis.analysesRevision]);

  // Números de um período nunca ficam sob o rótulo de outro. Ao recarregar o mesmo
  // período, os atuais continuam na tela.
  const stats = loaded?.range === range ? loaded.stats : null;
  const error = failure?.range === range ? failure.message : null;

  const decided = stats ? stats.wins + stats.draws + stats.losses : 0;
  const overallWinrate = stats && decided > 0 ? (stats.wins / decided) * 100 : null;

  return (
    <section className="page scroll">
      <header className="page__header">
        <h1 className="page__title">Dashboard</h1>
        <div className="page__actions">
          <Segmented
            label="Período"
            showLabel={false}
            value={range}
            onChange={onRangeChange}
            options={RANGE_OPTIONS}
          />
        </div>
      </header>

      {error && (
        <div className="banner banner--error" role="alert">
          {error}
        </div>
      )}

      {loading && !stats && (
        <div role="status" className="empty-inline">
          Carregando indicadores...
        </div>
      )}

      {stats && !stats.has_user && (
        <div className="empty-state">
          <h1>Configure seu usuário do chess.com</h1>
          <p>Informe seu usuário nas configurações para acompanhar seus indicadores e gráficos.</p>
          <button type="button" className="btn btn--primary" onClick={onOpenSettings}>
            Abrir Configurações
          </button>
        </div>
      )}

      {stats && stats.has_user && (
        <>
          {range === "all" && !stats.full_sync_complete && (
            <div className="banner banner--action">
              <span>
                O período &ldquo;Tudo&rdquo; cobre apenas as partidas já sincronizadas. Busque o
                histórico completo em Partidas para ver tudo.
              </span>
              <button type="button" className="btn btn--small" onClick={onOpenGames}>
                Ir para Partidas
              </button>
            </div>
          )}

          <div className="kpi-grid">
            <KpiCard
              eyebrow="Total de partidas"
              value={stats.total_games}
              sub={`${stats.analyzed_games} analisadas`}
            />
            <KpiCard
              eyebrow="Winrate geral"
              value={formatPercent(overallWinrate)}
              sub={
                <span className="wdl">
                  <span className="win">{stats.wins}V</span> ·{" "}
                  <span className="draw">{stats.draws}E</span> ·{" "}
                  <span className="loss">{stats.losses}D</span>
                </span>
              }
            />
            <KpiCard
              eyebrow="Winrate por cor"
              value={
                <span className="kpi__split">
                  <span>
                    <span className="swatch swatch--white" /> {formatPercent(stats.winrate_white)}
                  </span>
                  <span>
                    <span className="swatch swatch--black" /> {formatPercent(stats.winrate_black)}
                  </span>
                </span>
              }
              sub={`Brancas ${stats.games_white} jogos · Pretas ${stats.games_black} jogos`}
            />
            <KpiCard
              eyebrow="Precisão média"
              value={formatAccuracy(stats.avg_accuracy)}
              sub={`${stats.analyzed_games} analisadas`}
            />
          </div>

          <div className="dashboard__charts">
            <AccuracyTrend points={stats.accuracy_trend} onOpen={onOpenGame} />
            <MoveDistribution
              counts={stats.move_distribution}
              analyzedGames={stats.analyzed_games}
            />
          </div>

          <OpeningsTable openings={stats.top_openings} onOpenGames={onOpenGames} />
        </>
      )}
    </section>
  );
}
