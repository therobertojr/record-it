import { useMemo, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  escolherFicheiroLog,
  escolherPasta,
  lerLogDoDia,
  lerLogExecucao,
  listarGravacoesRecursivo,
  type GravacaoInfo,
  type ItemLogTimeline,
} from "../lib/api";

/**
 * Linha do tempo interativa (guia §6.4) — com o LOG REAL do Play It!
 * (AU-M25).
 *
 * O operador escolhe o ficheiro CSV do log de execução do dia e a
 * pasta base das gravações. A lista mostra os itens reais do log,
 * agrupados por hora; clicar num item que foi ao ar encontra o
 * ficheiro de gravação que cobre esse instante (o segmento da pasta
 * do dia com início mais recente até essa hora) e reproduz-o com o
 * MESMO reprodutor do Arquivo (`<audio>` + seek para o segundo
 * exato dentro do ficheiro).
 *
 * Sem log carregado, a aba não inventa dados: mostra o estado vazio
 * e o botão para escolher o log. Os itens que não foram ao ar
 * (`foi_ao_ar: false`) aparecem assinalados e não são clicáveis —
 * não há áudio deles na prova.
 */

/** Início (em segundos do dia) lido do nome do ficheiro
 *  `YYYY-MM-DD_HH-MM-SS_...`, ou null se o nome não seguir o padrão. */
function inicioSegundosDoNome(nome: string): number | null {
  const m = nome.match(/^(\d{4})-(\d{2})-(\d{2})_(\d{2})-(\d{2})-(\d{2})/);
  if (!m) return null;
  return Number(m[4]) * 3600 + Number(m[5]) * 60 + Number(m[6]);
}

/** Data (`YYYY-MM-DD`) e segundos do dia de um `started_at` ISO
 *  na hora da emissora (ex.: "2026-12-08T06:05:00-03:00"). Lê-se
 *  a string diretamente — sem converter para UTC — porque os nomes
 *  dos ficheiros de gravação também estão na hora da emissora. */
function dataESegundos(inicioIso: string): { data: string; segundos: number } | null {
  const m = inicioIso.match(
    /^(\d{4}-\d{2}-\d{2})T(\d{2}):(\d{2}):(\d{2})/,
  );
  if (!m) return null;
  return {
    data: m[1],
    segundos: Number(m[2]) * 3600 + Number(m[3]) * 60 + Number(m[4]),
  };
}

function formatarHora(segundos: number): string {
  const h = Math.floor(segundos / 3600);
  const m = Math.floor((segundos % 3600) / 60);
  const s = segundos % 60;
  const dois = (n: number) => String(n).padStart(2, "0");
  return `${dois(h)}:${dois(m)}:${dois(s)}`;
}

const ROTULO_TIPO: Record<string, string> = {
  musica: "Música",
  comercial: "Comercial",
  vinheta: "Vinheta",
  hora_certa: "Hora certa",
  texto: "Texto",
  trilha: "Trilha",
};

function rotuloTipo(tipo: string): string {
  return ROTULO_TIPO[tipo] ?? tipo;
}

/**
 * A pasta base da rádio vem da App (H9): é pedida no primeiro
 * arranque, fica guardada entre arranques e é a mesma dos
 * Relatórios — antes, cada aba tinha a sua e perdia-se ao fechar
 * a app.
 */
export default function LinhaDoTempo({
  pastaBase,
  aoMudarPastaBase,
}: {
  pastaBase: string;
  aoMudarPastaBase: (pasta: string) => void;
}) {
  const [caminhoLog, setCaminhoLog] = useState<string>("");
  const [itens, setItens] = useState<ItemLogTimeline[]>([]);
  const [pasta, setPasta] = useState<string>("Gravacoes");
  const [gravacoes, setGravacoes] = useState<GravacaoInfo[]>([]);
  const [selecionado, setSelecionado] = useState<ItemLogTimeline | null>(null);
  const [ficheiroAlvo, setFicheiroAlvo] = useState<GravacaoInfo | null>(null);
  const [offsetAlvo, setOffsetAlvo] = useState<number | null>(null);
  const [mensagem, setMensagem] = useState<string | null>(null);
  const [erro, setErro] = useState<string | null>(null);
  const [aCarregar, setACarregar] = useState(false);
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const offsetPendenteRef = useRef<number | null>(null);

  const porHora = useMemo(() => {
    const mapa = new Map<number, ItemLogTimeline[]>();
    for (const item of itens) {
      const parsed = dataESegundos(item.started_at);
      if (!parsed) continue;
      const h = Math.floor(parsed.segundos / 3600);
      const lista = mapa.get(h) ?? [];
      lista.push(item);
      mapa.set(h, lista);
    }
    return mapa;
  }, [itens]);

  const maxItensPorHora = Math.max(1, ...[...porHora.values()].map((l) => l.length));

  async function aoEscolherLog() {
    setErro(null);
    try {
      const escolhido = await escolherFicheiroLog();
      if (escolhido === null) return;
      setCaminhoLog(escolhido);
      setACarregar(true);
      const lista = await lerLogExecucao(escolhido);
      setItens(lista);
      setSelecionado(null);
      setFicheiroAlvo(null);
      setMensagem(
        lista.length === 0
          ? "O log não tem entradas."
          : `${lista.length} item(ns) no log de ${escolhido}.`,
      );
    } catch (e) {
      setErro(`Não foi possível ler o log: ${String(e)}`);
    } finally {
      setACarregar(false);
    }
  }

  /** A3: lê o log de HOJE a partir da pasta base da rádio, sem
   *  escolher o ficheiro à mão — o CSV diário `Logs/log-AAAA-MM-DD.csv`. */
  async function aoLerLogDoDia() {
    setErro(null);
    setACarregar(true);
    try {
      const lista = await lerLogDoDia(pastaBase);
      setCaminhoLog(`Log de hoje (${pastaBase})`);
      setItens(lista);
      setSelecionado(null);
      setFicheiroAlvo(null);
      setMensagem(
        lista.length === 0
          ? "O log de hoje não tem entradas."
          : `${lista.length} item(ns) no log de hoje.`,
      );
    } catch (e) {
      setErro(`Não foi possível ler o log de hoje: ${String(e)}`);
    } finally {
      setACarregar(false);
    }
  }

  async function aoEscolherPasta() {
    try {
      const escolhido = await escolherPasta("Escolher a pasta base das gravações");
      if (escolhido !== null) setPasta(escolhido);
    } catch (e) {
      setErro(`Não foi possível abrir o seletor de pastas: ${String(e)}`);
    }
  }

  async function aoListarGravacoes() {
    setErro(null);
    setACarregar(true);
    try {
      const lista = await listarGravacoesRecursivo(pasta);
      setGravacoes(lista);
      setMensagem(
        lista.length === 0
          ? "Nenhuma gravação encontrada nesta pasta."
          : `${lista.length} gravação(ões) encontrada(s).`,
      );
    } catch (e) {
      setErro(`Não foi possível listar as gravações: ${String(e)}`);
    } finally {
      setACarregar(false);
    }
  }

  /** Encontra o ficheiro de gravação que cobre o instante do item:
   *  o segmento do dia com início mais recente até essa hora. */
  function ficheiroQueCobre(item: ItemLogTimeline): {
    ficheiro: GravacaoInfo;
    offset: number;
  } | null {
    const parsed = dataESegundos(item.started_at);
    if (!parsed) return null;
    let melhor: { ficheiro: GravacaoInfo; offset: number } | null = null;
    for (const g of gravacoes) {
      if (!g.nome.startsWith(parsed.data)) continue;
      const inicio = inicioSegundosDoNome(g.nome);
      if (inicio === null || inicio > parsed.segundos) continue;
      const offset = parsed.segundos - inicio;
      if (melhor === null || inicio > inicioSegundosDoNome(melhor.ficheiro.nome)!) {
        melhor = { ficheiro: g, offset };
      }
    }
    return melhor;
  }

  function saltarPara(item: ItemLogTimeline) {
    setErro(null);
    if (!item.foi_ao_ar) {
      setErro("Este item não foi ao ar — não há áudio dele na prova.");
      return;
    }
    if (gravacoes.length === 0) {
      setErro(
        "Primeiro liste as gravações (botão \"Listar gravações\") para o salto encontrar o ficheiro.",
      );
      return;
    }
    const alvo = ficheiroQueCobre(item);
    if (alvo === null) {
      const parsed = dataESegundos(item.started_at);
      setErro(
        `Não há ficheiro de gravação que cubra as ${parsed ? formatarHora(parsed.segundos) : item.started_at} — verifique a pasta base das gravações.`,
      );
      return;
    }
    setSelecionado(item);
    setFicheiroAlvo(alvo.ficheiro);
    setOffsetAlvo(alvo.offset);
    offsetPendenteRef.current = alvo.offset;
    requestAnimationFrame(() => {
      audioRef.current?.load();
    });
    setMensagem(
      `A reproduzir ${alvo.ficheiro.nome} a partir das ${formatarHora(dataESegundos(item.started_at)?.segundos ?? 0)} ` +
        `(${formatarHora(alvo.offset)} dentro do ficheiro).`,
    );
  }

  function aoAudioPronto() {
    // O mesmo reprodutor do Arquivo: quando os metadados chegam,
    // salta para o segundo pedido e reproduz.
    const audio = audioRef.current;
    const offset = offsetPendenteRef.current;
    if (!audio || offset === null) return;
    offsetPendenteRef.current = null;
    audio.currentTime = offset;
    void audio.play();
  }

  return (
    <section className="painel" aria-label="Linha do tempo">
      <h2>Linha do tempo</h2>
      <p className="muted">
        Navegue na gravação por hora, a partir do log de execução real
        do Play It!. Clique num item que foi ao ar para ouvir a prova
        nesse segundo exato — o mesmo reprodutor do Arquivo.
      </p>

      <div className="grade-campos">
        <div className="campo">
          <label htmlFor="linha-pasta-base">Pasta base da rádio (log de hoje)</label>
          <input
            id="linha-pasta-base"
            type="text"
            value={pastaBase}
            onChange={(e) => aoMudarPastaBase(e.target.value)}
            placeholder="~/Radio  (ex.: /home/operador/Radio)"
          />
          <small>
            <button
              type="button"
              className="botao"
              onClick={async () => {
                const escolhida = await escolherPasta("Escolher a pasta base da rádio");
                if (escolhida) aoMudarPastaBase(escolhida);
              }}
            >
              Escolher pasta…
            </button>{" "}
            <button
              type="button"
              className="botao botao-primario"
              disabled={aCarregar || pastaBase.trim() === ""}
              onClick={() => void aoLerLogDoDia()}
            >
              Ler o log de hoje
            </button>
          </small>
        </div>
        <div className="campo">
          <label htmlFor="linha-log">Log de execução (CSV do Play It!)</label>
          <input
            id="linha-log"
            type="text"
            value={caminhoLog}
            placeholder="Escolha o ficheiro CSV do log do dia"
            onChange={(e) => setCaminhoLog(e.target.value)}
          />
          <small>
            <button
              type="button"
              className="botao"
              disabled={aCarregar}
              onClick={() => void aoEscolherLog()}
            >
              Escolher log…
            </button>
          </small>
        </div>
        <div className="campo">
          <label htmlFor="linha-pasta">Pasta base das gravações</label>
          <input
            id="linha-pasta"
            type="text"
            value={pasta}
            onChange={(e) => setPasta(e.target.value)}
          />
          <small>
            <button
              type="button"
              className="botao"
              onClick={() => void aoEscolherPasta()}
            >
              Escolher pasta…
            </button>{" "}
            <button
              type="button"
              className="botao botao-primario"
              disabled={aCarregar}
              onClick={() => void aoListarGravacoes()}
            >
              Listar gravações
            </button>
          </small>
        </div>
      </div>

      {itens.length === 0 ? (
        <p className="muted">
          Nenhum log carregado. Leia o log de hoje a partir da pasta base
          da rádio, ou escolha o ficheiro CSV do log do dia, para ver aqui
          os itens reais, por hora, com salto para a prova.
        </p>
      ) : (
        <>
          <div className="linha-tempo" aria-label="Itens por hora">
            {Array.from({ length: 24 }, (_, h) => {
              const lista = porHora.get(h) ?? [];
              const pct = Math.round((lista.length / maxItensPorHora) * 100);
              return (
                <div className="hora-linha" key={h}>
                  <span className="hora">{String(h).padStart(2, "0")}:00</span>
                  <div className="barra" aria-hidden="true">
                    <div
                      className="preenchimento"
                      style={{ width: `${pct}%` }}
                    />
                  </div>
                  <span className="contador">
                    {lista.length === 0
                      ? "sem registo"
                      : `${lista.length} ${lista.length === 1 ? "item" : "itens"}`}
                  </span>
                </div>
              );
            })}
          </div>

          <h3>Log de execução ({caminhoLog})</h3>
          <table className="tabela">
            <thead>
              <tr>
                <th>Hora</th>
                <th>Tipo</th>
                <th>Código</th>
                <th>Título</th>
                <th>Ficheiro de gravação</th>
              </tr>
            </thead>
            <tbody>
              {itens.map((item) => {
                const parsed = dataESegundos(item.started_at);
                const alvo = item.foi_ao_ar ? ficheiroQueCobre(item) : null;
                return (
                  <tr
                    key={`${item.started_at}-${item.codigo ?? ""}-${item.titulo}`}
                    className={`clicavel ${selecionado === item ? "selecionada" : ""}`}
                    onClick={() => saltarPara(item)}
                    title={
                      !item.foi_ao_ar
                        ? "Não foi ao ar — sem áudio na prova"
                        : alvo
                          ? `Clique para ouvir ${alvo.ficheiro.nome} a partir das ${parsed ? formatarHora(parsed.segundos) : ""}`
                          : "Sem ficheiro de gravação para este instante — liste as gravações"
                    }
                  >
                    <td className="mono">
                      {parsed ? formatarHora(parsed.segundos) : item.started_at}
                    </td>
                    <td>
                      <span
                        className={`etiqueta-tipo ${item.tipo.replace("_", "-")}`}
                      >
                        {rotuloTipo(item.tipo)}
                      </span>
                      {!item.foi_ao_ar && <small> — não foi ao ar</small>}
                    </td>
                    <td className="mono">{item.codigo ?? "—"}</td>
                    <td>
                      {item.titulo}
                      <br />
                      <small>{item.artista}</small>
                    </td>
                    <td className="mono">
                      {alvo ? alvo.ficheiro.nome : "—"}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </>
      )}

      {ficheiroAlvo && selecionado && offsetAlvo !== null && (
        <div className="painel" aria-label="Reprodutor">
          <h3>
            Escuta — {selecionado.titulo} ({selecionado.codigo ?? "sem código"})
          </h3>
          <audio
            ref={audioRef}
            controls
            preload="metadata"
            src={convertFileSrc(ficheiroAlvo.caminho)}
            onLoadedMetadata={aoAudioPronto}
            style={{ width: "100%" }}
          />
          <p className="muted">
            Ficheiro: {ficheiroAlvo.nome} · Salto para{" "}
            {formatarHora(offsetAlvo)} dentro do ficheiro (hora no ar:{" "}
            {dataESegundos(selecionado.started_at)
              ? formatarHora(dataESegundos(selecionado.started_at)!.segundos)
              : selecionado.started_at}
            ).
          </p>
        </div>
      )}

      {mensagem && <div className="resultado ok">{mensagem}</div>}
      {erro && <div className="resultado erro">{erro}</div>}
    </section>
  );
}
