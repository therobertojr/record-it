import { useMemo, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  descarregarTexto,
  escolherPasta,
  exportarGravacoesCsv,
  listarGravacoesRecursivo,
  type GravacaoInfo,
} from "../lib/api";

function formatarBytes(bytes: number): string {
  if (bytes >= 1_000_000_000) return `${(bytes / 1_000_000_000).toFixed(2).replace(".", ",")} GB`;
  if (bytes >= 1_000_000) return `${(bytes / 1_000_000).toFixed(1).replace(".", ",")} MB`;
  return `${Math.round(bytes / 1000)} kB`;
}

/** Início (em segundos do dia) lido do nome do ficheiro
 *  `YYYY-MM-DD_HH-MM-SS_...`, ou null se o nome não seguir o padrão. */
function inicioSegundosDoNome(nome: string): number | null {
  const m = nome.match(/^(\d{4})-(\d{2})-(\d{2})_(\d{2})-(\d{2})-(\d{2})/);
  if (!m) return null;
  return Number(m[4]) * 3600 + Number(m[5]) * 60 + Number(m[6]);
}

function segundosDeHora(hora: string): number | null {
  const m = hora.match(/^(\d{1,2}):(\d{2})(?::(\d{2}))?$/);
  if (!m) return null;
  return Number(m[1]) * 3600 + Number(m[2]) * 60 + Number(m[3] ?? 0);
}

function formatarHora(segundos: number): string {
  const h = Math.floor(segundos / 3600);
  const m = Math.floor((segundos % 3600) / 60);
  const s = segundos % 60;
  const dois = (n: number) => String(n).padStart(2, "0");
  return `${dois(h)}:${dois(m)}:${dois(s)}`;
}

export default function ArquivoGravacoes() {
  const [pasta, setPasta] = useState<string>("Gravacoes");
  const [lista, setLista] = useState<GravacaoInfo[]>([]);
  const [data, setData] = useState<string>("");
  const [horaInicio, setHoraInicio] = useState<string>("");
  const [horaFim, setHoraFim] = useState<string>("");
  const [texto, setTexto] = useState<string>("");
  const [selecionado, setSelecionado] = useState<GravacaoInfo | null>(null);
  const [saltarPara, setSaltarPara] = useState<string>("");
  const [mensagem, setMensagem] = useState<string | null>(null);
  const [erro, setErro] = useState<string | null>(null);
  const [aCarregar, setACarregar] = useState(false);
  const audioRef = useRef<HTMLAudioElement | null>(null);

  const filtrados = useMemo(() => {
    const inicioFiltro = horaInicio.trim() === "" ? null : segundosDeHora(horaInicio.trim());
    const fimFiltro = horaFim.trim() === "" ? null : segundosDeHora(horaFim.trim());
    const textoFiltro = texto.trim().toLowerCase();
    return lista.filter((g) => {
      if (data !== "" && !g.nome.startsWith(data) && !g.caminho.includes(data)) return false;
      if (textoFiltro !== "" && !g.nome.toLowerCase().includes(textoFiltro)) return false;
      if (inicioFiltro !== null || fimFiltro !== null) {
        const inicio = inicioSegundosDoNome(g.nome);
        if (inicio === null) return false;
        if (inicioFiltro !== null && inicio < inicioFiltro) return false;
        if (fimFiltro !== null && inicio > fimFiltro) return false;
      }
      return true;
    });
  }, [lista, data, horaInicio, horaFim, texto]);

  async function aoEscolherPasta() {
    setErro(null);
    try {
      const escolhido = await escolherPasta("Escolher a pasta base das gravações");
      if (escolhido !== null) setPasta(escolhido);
    } catch (e) {
      setErro(`Não foi possível abrir o seletor de pastas: ${String(e)}`);
    }
  }

  async function aoListar() {
    setErro(null);
    setMensagem(null);
    setACarregar(true);
    try {
      const resultado = await listarGravacoesRecursivo(pasta);
      setLista(resultado);
      setMensagem(
        resultado.length === 0
          ? "Nenhuma gravação encontrada nesta pasta."
          : `${resultado.length} gravação(ões) encontrada(s).`,
      );
    } catch (e) {
      setErro(`Não foi possível listar as gravações: ${String(e)}`);
    } finally {
      setACarregar(false);
    }
  }

  async function aoExportarCsv() {
    setErro(null);
    try {
      const csv = await exportarGravacoesCsv(pasta);
      descarregarTexto("gravacoes.csv", csv, "text/csv;charset=utf-8");
      setMensagem("Lista de gravações exportada em CSV (gravacoes.csv).");
    } catch (e) {
      setErro(`Não foi possível exportar a lista: ${String(e)}`);
    }
  }

  function aoOuvir(g: GravacaoInfo) {
    setSelecionado(g);
    setSaltarPara("");
    // O elemento <audio> recebe o novo src; a reprodução começa
    // no início do ficheiro (o utilizador pode saltar abaixo).
    requestAnimationFrame(() => {
      audioRef.current?.load();
    });
  }

  function aoSaltar() {
    const segundos = segundosDeHora(saltarPara.trim());
    if (segundos === null || !audioRef.current) {
      setErro("Hora inválida para o salto (use HH:MM ou HH:MM:SS).");
      return;
    }
    const inicio = selecionado ? inicioSegundosDoNome(selecionado.nome) : null;
    // O salto é a posição dentro do ficheiro: hora pedida menos a
    // hora de início do segmento.
    const offset = inicio === null ? segundos : segundos - inicio;
    if (offset < 0) {
      setErro("A hora pedida é anterior ao início deste ficheiro de gravação.");
      return;
    }
    setErro(null);
    audioRef.current.currentTime = offset;
    void audioRef.current.play();
    setMensagem(
      `A reproduzir ${selecionado?.nome} a partir das ${saltarPara.trim()} ` +
        `(${formatarHora(offset)} dentro do ficheiro).`,
    );
  }

  return (
    <section className="painel" aria-label="Arquivo de gravações">
      <h2>Arquivo de gravações</h2>
      <p className="muted">
        Pesquise as gravações por data e hora, ouça um segmento a partir
        de um timestamp e exporte a lista em CSV. Ouvir uma gravação não
        a altera — a gravação é prova e não pode ser editada.
      </p>

      <div className="grade-campos">
        <div className="campo">
          <label htmlFor="arquivo-pasta">Pasta base das gravações</label>
          <input
            id="arquivo-pasta"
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
            </button>
          </small>
        </div>
        <div className="campo">
          <label htmlFor="arquivo-data">Data (AAAA-MM-DD)</label>
          <input
            id="arquivo-data"
            type="date"
            value={data}
            onChange={(e) => setData(e.target.value)}
          />
        </div>
        <div className="campo">
          <label htmlFor="arquivo-hora-inicio">Hora inicial (HH:MM)</label>
          <input
            id="arquivo-hora-inicio"
            type="time"
            value={horaInicio}
            onChange={(e) => setHoraInicio(e.target.value)}
          />
        </div>
        <div className="campo">
          <label htmlFor="arquivo-hora-fim">Hora final (HH:MM)</label>
          <input
            id="arquivo-hora-fim"
            type="time"
            value={horaFim}
            onChange={(e) => setHoraFim(e.target.value)}
          />
        </div>
        <div className="campo">
          <label htmlFor="arquivo-texto">Pesquisa por nome</label>
          <input
            id="arquivo-texto"
            type="text"
            value={texto}
            placeholder="ex.: loopback, 06-00"
            onChange={(e) => setTexto(e.target.value)}
          />
        </div>
      </div>

      <div className="linha-botoes">
        <button type="button" className="botao botao-primario" disabled={aCarregar} onClick={aoListar}>
          Listar gravações
        </button>
        <button type="button" className="botao" disabled={aCarregar} onClick={aoExportarCsv}>
          Exportar lista (CSV)
        </button>
      </div>

      {selecionado && (
        <div className="painel" aria-label="Reprodutor">
          <h3>Escuta — {selecionado.nome}</h3>
          <audio
            ref={audioRef}
            controls
            preload="metadata"
            src={convertFileSrc(selecionado.caminho)}
            style={{ width: "100%" }}
          />
          <div className="grade-campos" style={{ marginTop: 8 }}>
            <div className="campo">
              <label htmlFor="saltar-hora">Saltar para a hora (HH:MM:SS)</label>
              <input
                id="saltar-hora"
                type="text"
                value={saltarPara}
                placeholder="ex.: 06:14:32"
                onChange={(e) => setSaltarPara(e.target.value)}
              />
            </div>
            <div className="campo">
              <label>&nbsp;</label>
              <button type="button" className="botao" onClick={aoSaltar}>
                Saltar e reproduzir
              </button>
            </div>
          </div>
          <p className="muted">
            Início do ficheiro:{" "}
            {inicioSegundosDoNome(selecionado.nome) !== null
              ? formatarHora(inicioSegundosDoNome(selecionado.nome) as number)
              : "desconhecido"}{" "}
            · Tamanho: {formatarBytes(selecionado.tamanho_bytes)} · Modificado:{" "}
            {selecionado.modificado_em}
          </p>
        </div>
      )}

      {filtrados.length > 0 && (
        <table className="tabela">
          <thead>
            <tr>
              <th>Ficheiro</th>
              <th>Início</th>
              <th>Tamanho</th>
              <th>Modificado</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {filtrados.map((g) => (
              <tr key={g.caminho} className={selecionado?.caminho === g.caminho ? "selecionada" : ""}>
                <td className="mono">{g.nome}</td>
                <td className="mono">
                  {inicioSegundosDoNome(g.nome) !== null
                    ? formatarHora(inicioSegundosDoNome(g.nome) as number)
                    : "—"}
                </td>
                <td className="mono">{formatarBytes(g.tamanho_bytes)}</td>
                <td className="mono">{g.modificado_em}</td>
                <td>
                  <button type="button" className="botao" onClick={() => aoOuvir(g)}>
                    Ouvir
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      {mensagem && <div className="resultado ok">{mensagem}</div>}
      {erro && <div className="resultado erro">{erro}</div>}
    </section>
  );
}
