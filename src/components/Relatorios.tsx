import { useState } from "react";
import Icone from "./Icone";
import {
  calcularHash,
  descarregarTexto,
  escolherPasta,
  gerarComprovanteCsv,
  gerarRelatorioCsv,
  lerLogDoDiaCsv,
  relatorioAuditoriaCsvDoLog,
  relatorioEcadCsvDoLog,
  relatorioMusicasDoLog,
  relatorioSpotsDoLog,
  type EcadRecord,
  type LinhaComprovante,
} from "../lib/api";

/**
 * Relatórios (guia §6.4).
 *
 * - Relatório de auditoria agregado por ficheiro (CSV): a partir do
 *   log do Play It!, uma linha por ficheiro com nome, título/artista
 *   (ID3 do cadastro), código, número de veiculações, primeira e
 *   última veiculação e a lista de horários. É o relatório de
 *   auditoria da emissora (decisão de 08/12/2026).
 * - Relatórios por execução em CSV (músicas, spots): uma linha por
 *   veiculação, para conferência na planilha.
 * - Comprovante de anunciante (CSV): cliente, spot, data/hora de cada
 *   veiculação, ficheiro de gravação + timestamp dentro do ficheiro.
 *
 * A exportação `.exp` está **em pausa** por decisão da emissora
 * (08/12/2026) e não aparece nesta tela: o relatório de auditoria é
 * o CSV simples. O código de validação do `.exp` continua guardado
 * no `radio-core` para o dia em que a emissora voltar a precisar
 * dele — ver `docs/RELATORIOS.md`.
 *
 * Os dados de exemplo abaixo são os mesmos de `fixtures/log-exemplo.csv`.
 * No v1, vêm do log de execução do Play It! (`PlayLog` do radio-core).
 */

// Dados de exemplo — espelham fixtures/log-exemplo.csv (SHA-256 fictícios).
const ECAD_EXEMPLO: EcadRecord[] = [
  {
    data_hora: "2026-12-08T06:01:08",
    titulo: "Exemplo de música — Artista Exemplo",
    artista: "Artista Exemplo",
    album: "Álbum Exemplo",
    genero: "Sertanejo",
    duracao_segundos: 214,
    codigo: "1234",
    sha256:
      "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1",
  },
  {
    data_hora: "2026-12-08T06:04:42",
    titulo: "Outra música de exemplo",
    artista: "Cantora Exemplo",
    album: "Álbum Exemplo 2",
    genero: "MPB",
    duracao_segundos: 198,
    codigo: "0871",
    sha256:
      "b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2",
  },
];

const COMPROVANTE_EXEMPLO: LinhaComprovante[] = [
  {
    data_hora: "2026-12-08T06:00:08",
    codigo: "0055",
    titulo: "Spot — Supermercado Bom Preço",
    cliente: "Supermercado Bom Preço",
    duracao_segundos: 30,
    ficheiro_gravacao: "2026-12-08_06-00-00_mix.mp3",
    timestamp_no_ficheiro: "00:00:08",
    sha256_gravacao:
      "c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3",
  },
  {
    data_hora: "2026-12-08T06:00:38",
    codigo: "0023",
    titulo: "Spot — Farmácia Central",
    cliente: "Farmácia Central",
    duracao_segundos: 30,
    ficheiro_gravacao: "2026-12-08_06-00-00_mix.mp3",
    timestamp_no_ficheiro: "00:00:38",
    sha256_gravacao:
      "c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3",
  },
];

export default function Relatorios() {
  const [resultado, setResultado] = useState<string | null>(null);
  const [erro, setErro] = useState<string | null>(null);
  const [aProcessar, setAProcessar] = useState(false);
  const [ultimoCsv, setUltimoCsv] = useState<string | null>(null);
  const [ultimoComprovante, setUltimoComprovante] = useState<string | null>(
    null,
  );
  const [caminhoHash, setCaminhoHash] = useState(
    "Gravacoes/2026-12-08/2026-12-08_06-00-00_mix.mp3",
  );
  const [hashResultado, setHashResultado] = useState<string | null>(null);
  const [logCsv, setLogCsv] = useState("");
  const [pastaBase, setPastaBase] = useState("");
  const [ultimoRelatorioLog, setUltimoRelatorioLog] = useState<string | null>(
    null,
  );
  const [nomeRelatorioLog, setNomeRelatorioLog] = useState("relatorio.csv");

  async function correr<T>(fn: () => Promise<T>, aoOk: (v: T) => void) {
    setErro(null);
    setResultado(null);
    setAProcessar(true);
    try {
      const valor = await fn();
      aoOk(valor);
    } catch (e) {
      setErro(`Falha ao gerar o relatório: ${String(e)}`);
    } finally {
      setAProcessar(false);
    }
  }

  return (
    <section className="painel" aria-label="Relatórios">
      <h2>Relatórios</h2>
      <p className="muted">
        Todos os relatórios nascem do log de execução do Play It! (fonte da
        verdade), cruzado com o cadastro (ID3 + SHA-256) e com a gravação.
        A secção "Relatórios a partir do log do Play It!" lê o CSV do log
        diretamente; as secções abaixo usam os dados de exemplo (
        <code>fixtures/log-exemplo.csv</code>) para demonstração.
      </p>

      <div className="aviso">
        <strong>Relatório de auditoria:</strong> o relatório da
        emissora é o CSV simples — uma linha por ficheiro, com nome,
        título/artista, código, número de veiculações e horários (ver{" "}
        <code>docs/RELATORIOS.md</code> §2). A exportação{" "}
        <code>.exp</code> está em pausa por decisão da emissora
        (08/12/2026) e não é oferecida nesta tela.
      </div>

      <h3>Relatórios a partir do log do Play It!</h3>
      <p className="muted">
        Por omissão, lê o CSV diário de hoje a partir da pasta base da
        rádio (<code>Logs/log-AAAA-MM-DD.csv</code>, gravado pelo Play
        It! em append). A colagem manual continua disponível como
        alternativa — log de outro dia, ou de outra máquina.
      </p>
      <div className="grade-campos">
        <div className="campo">
          <label htmlFor="relatorios-pasta-base">Pasta base da rádio</label>
          <input
            id="relatorios-pasta-base"
            type="text"
            value={pastaBase}
            onChange={(e) => setPastaBase(e.target.value)}
            placeholder="~/Radio  (ex.: /home/operador/Radio)"
          />
          <small>
            <button
              type="button"
              className="botao"
              onClick={async () => {
                const escolhida = await escolherPasta(
                  "Escolher a pasta base da rádio",
                );
                if (escolhida) setPastaBase(escolhida);
              }}
            >
              Escolher pasta…
            </button>{" "}
            <button
              type="button"
              className="botao botao-filled"
              disabled={aProcessar || pastaBase.trim() === ""}
              onClick={() =>
                correr(() => lerLogDoDiaCsv(pastaBase), (texto) => {
                  setLogCsv(texto);
                  const linhas = texto.trim().split("\n").length - 1;
                  setResultado(
                    `Log de hoje lido da pasta base: ${linhas} ${linhas === 1 ? "entrada" : "entradas"}. Gere o relatório abaixo.`,
                  );
                })
              }
            >
              Ler o log de hoje
            </button>
          </small>
        </div>
      </div>
      <p className="muted">
        Ou cole aqui o CSV do log de execução do Play It! (comando{" "}
        <code>motor_log_csv</code>) ou o conteúdo de{" "}
        <code>fixtures/log-exemplo.csv</code>. O relatório nasce do log
        (fonte da verdade); sem cadastro, usa os títulos/artistas do
        próprio log e assinala a divergência só quando há cadastro para
        cruzar (o índice do acervo chega com o Registrar).
      </p>
      <div className="grade-campos">
        <div className="campo">
          <label htmlFor="log-csv">Log de execução (CSV do Play It!)</label>
          <textarea
            id="log-csv"
            rows={6}
            value={logCsv}
            onChange={(e) => setLogCsv(e.target.value)}
            placeholder="started_at,ended_at,track_code,title_snapshot,artist_snapshot,sha256_snapshot,item_type,origin,operator,aired,cut_reason"
          />
        </div>
      </div>
      <div className="linha-botoes">
        <button
          type="button"
          className="botao botao-filled"
          disabled={aProcessar || logCsv.trim() === ""}
          onClick={() =>
            correr(() => relatorioAuditoriaCsvDoLog(logCsv), (texto) => {
              setUltimoRelatorioLog(texto);
              setNomeRelatorioLog("relatorio-auditoria.csv");
              setResultado(
                `Relatório de auditoria agregado por ficheiro (CSV):\n\n${texto}`,
              );
            })
          }
        >
          Auditoria por ficheiro (CSV)
        </button>
        <button
          type="button"
          className="botao"
          disabled={aProcessar || logCsv.trim() === ""}
          onClick={() =>
            correr(() => relatorioMusicasDoLog(logCsv), (texto) => {
              setUltimoRelatorioLog(texto);
              setNomeRelatorioLog("relatorio-musicas.csv");
              setResultado(`Relatório de músicas (a partir do log):\n\n${texto}`);
            })
          }
        >
          Músicas (CSV)
        </button>
        <button
          type="button"
          className="botao"
          disabled={aProcessar || logCsv.trim() === ""}
          onClick={() =>
            correr(() => relatorioSpotsDoLog(logCsv), (texto) => {
              setUltimoRelatorioLog(texto);
              setNomeRelatorioLog("relatorio-spots.csv");
              setResultado(`Relatório de spots (a partir do log):\n\n${texto}`);
            })
          }
        >
          Spots (comprovante, CSV)
        </button>
        <button
          type="button"
          className="botao"
          disabled={aProcessar || logCsv.trim() === ""}
          onClick={() =>
            correr(() => relatorioEcadCsvDoLog(logCsv), (texto) => {
              setUltimoRelatorioLog(texto);
              setNomeRelatorioLog("relatorio-musicas-execucao.csv");
              setResultado(
                `Relatório de músicas por execução (CSV):\n\n${texto}`,
              );
            })
          }
        >
          Músicas por execução (CSV)
        </button>
        {ultimoRelatorioLog && (
          <button
            type="button"
            className="botao"
            onClick={() =>
              descarregarTexto(
                nomeRelatorioLog,
                ultimoRelatorioLog,
                "text/csv;charset=utf-8",
              )
            }
          >
            <Icone nome="download" tamanho={18} />
            Descarregar .csv
          </button>
        )}
      </div>

      <h3>Execução musical — dados de exemplo (CSV)</h3>
      <p className="muted">
        Os mesmos dados de exemplo de <code>fixtures/log-exemplo.csv</code>,
        para conferir o formato do CSV na planilha.
      </p>
      <div className="linha-botoes">
        <button
          type="button"
          className="botao"
          disabled={aProcessar}
          onClick={() =>
            correr(() => gerarRelatorioCsv(ECAD_EXEMPLO), (texto) => {
              setUltimoCsv(texto);
              setResultado(
                `Relatório em CSV gerado com ${ECAD_EXEMPLO.length} registos:\n\n${texto}`,
              );
            })
          }
        >
          Gerar CSV (conferência)
        </button>
        {ultimoCsv && (
          <button
            type="button"
            className="botao"
            onClick={() =>
              descarregarTexto(
                "relatorio-exemplo.csv",
                ultimoCsv,
                "text/csv;charset=utf-8",
              )
            }
          >
            <Icone nome="download" tamanho={18} />
            Descarregar .csv
          </button>
        )}
      </div>

      <h3>Veiculação de spots — comprovante de anunciante</h3>
      <p className="muted">
        Indica o ficheiro de gravação e o timestamp exato de cada
        veiculação, com o SHA-256 da gravação, para o anunciante poder
        verificar o ficheiro recebido.
      </p>
      <div className="linha-botoes">
        <button
          type="button"
          className="botao botao-filled"
          disabled={aProcessar}
          onClick={() =>
            correr(
              () => gerarComprovanteCsv(COMPROVANTE_EXEMPLO),
              (texto) => {
                setUltimoComprovante(texto);
                setResultado(
                  `Comprovante gerado com ${COMPROVANTE_EXEMPLO.length} veiculações:\n\n${texto}`,
                );
              },
            )
          }
        >
          Gerar comprovante (CSV)
        </button>
        {ultimoComprovante && (
          <button
            type="button"
            className="botao"
            onClick={() =>
              descarregarTexto(
                "comprovante-2026-12-08.csv",
                ultimoComprovante,
                "text/csv;charset=utf-8",
              )
            }
          >
            <Icone nome="download" tamanho={18} />
            Descarregar comprovante .csv
          </button>
        )}
      </div>
      <p className="muted">
        TODO: comprovante em PDF — a geração de PDF (biblioteca e layout)
        ainda está por decidir; o CSV já cobre o conteúdo completo do
        comprovante. Ver <code>docs/RELATORIOS.md</code>.
      </p>

      <h3>Auditoria de ficheiro — SHA-256 + MD5</h3>
      <p className="muted">
        Calcula os dois hashes de um ficheiro. O SHA-256 é o hash de
        auditoria; o MD5 serve só para compatibilidade e deteção de
        duplicados — nunca como prova de integridade.
      </p>
      <div className="grade-campos">
        <div className="campo">
          <label htmlFor="caminho-hash">Caminho do ficheiro</label>
          <input
            id="caminho-hash"
            type="text"
            value={caminhoHash}
            onChange={(e) => setCaminhoHash(e.target.value)}
          />
        </div>
      </div>
      <div className="linha-botoes">
        <button
          type="button"
          className="botao"
          disabled={aProcessar}
          onClick={() =>
            correr(() => calcularHash(caminhoHash), ([sha256, md5]) => {
              setHashResultado(
                `SHA-256: ${sha256}\nMD5:     ${md5}`,
              );
              setResultado(
                `SHA-256: ${sha256}\nMD5:     ${md5}`,
              );
            })
          }
        >
          Calcular SHA-256 + MD5
        </button>
      </div>
      {hashResultado && (
        <div className="resultado ok">{hashResultado}</div>
      )}

      {resultado && <div className="resultado ok">{resultado}</div>}
      {erro && <div className="resultado erro">{erro}</div>}
    </section>
  );
}
