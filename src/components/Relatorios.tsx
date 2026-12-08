import { useState } from "react";
import Icone from "./Icone";
import {
  calcularHash,
  descarregarTexto,
  gerarComprovanteCsv,
  gerarRelatorioCsv,
  gerarRelatorioEcad,
  relatorioEcadCsvDoLog,
  relatorioMusicasDoLog,
  relatorioSpotsDoLog,
  type EcadRecord,
  type LinhaComprovante,
} from "../lib/api";

/**
 * Relatórios (guia §6.4).
 *
 * - Relatório ECAD (.exp): gerado no backend pelo `radio-core`
 *   (`validate_ecad_record` + `to_exp_line`). O botão mostra o
 *   conteúdo gerado e permite descarregar o ficheiro `.exp`.
 * - CSV do relatório ECAD: para conferência na planilha.
 * - Comprovante de anunciante (CSV): cliente, spot, data/hora de cada
 *   veiculação, ficheiro de gravação + timestamp dentro do ficheiro.
 *
 * AVISO ECAD: o layout `.exp` real ainda precisa de ser confirmado
 * com o ECAD (ou com um `.exp` real da emissora). O `radio-core`
 * expõe a validação de layout; este scaffold NÃO inventa o layout
 * definitivo — ver `docs/RELATORIOS.md`.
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
  const [ultimoExp, setUltimoExp] = useState<string | null>(null);
  const [ultimoCsv, setUltimoCsv] = useState<string | null>(null);
  const [ultimoComprovante, setUltimoComprovante] = useState<string | null>(
    null,
  );
  const [caminhoHash, setCaminhoHash] = useState(
    "Gravacoes/2026-12-08/2026-12-08_06-00-00_mix.mp3",
  );
  const [hashResultado, setHashResultado] = useState<string | null>(null);
  const [logCsv, setLogCsv] = useState("");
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
        <strong>Aviso ECAD:</strong> o layout do ficheiro <code>.exp</code>{" "}
        ainda precisa de ser confirmado com o ECAD (ou com um{" "}
        <code>.exp</code> real da emissora). O backend valida o layout
        antes de exportar; se a validação falhar, o relatório não é
        emitido e o erro é mostrado aqui. Não foi inventado nenhum layout
        definitivo neste scaffold.
      </div>

      <h3>Relatórios a partir do log do Play It!</h3>
      <p className="muted">
        Cola aqui o CSV do log de execução do Play It! (comando{" "}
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
            correr(() => relatorioMusicasDoLog(logCsv), (texto) => {
              setUltimoRelatorioLog(texto);
              setNomeRelatorioLog("relatorio-musicas.csv");
              setResultado(`Relatório de músicas (a partir do log):\n\n${texto}`);
            })
          }
        >
          Músicas (ECAD, CSV)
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
              setNomeRelatorioLog("relatorio-ecad.csv");
              setResultado(`Relatório ECAD em CSV (formato próprio):\n\n${texto}`);
            })
          }
        >
          ECAD (CSV próprio)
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

      <h3>Execução musical — ECAD</h3>
      <div className="linha-botoes">
        <button
          type="button"
          className="botao botao-filled"
          disabled={aProcessar}
          onClick={() =>
            correr(() => gerarRelatorioEcad(ECAD_EXEMPLO), (texto) => {
              setUltimoExp(texto);
              setResultado(
                `Relatório ECAD (.exp) gerado com ${ECAD_EXEMPLO.length} registos:\n\n${texto}`,
              );
            })
          }
        >
          Gerar relatório ECAD (.exp)
        </button>
        <button
          type="button"
          className="botao"
          disabled={aProcessar}
          onClick={() =>
            correr(() => gerarRelatorioCsv(ECAD_EXEMPLO), (texto) => {
              setUltimoCsv(texto);
              setResultado(
                `Relatório ECAD em CSV gerado com ${ECAD_EXEMPLO.length} registos:\n\n${texto}`,
              );
            })
          }
        >
          Gerar CSV (conferência)
        </button>
        {ultimoExp && (
          <button
            type="button"
            className="botao"
            onClick={() =>
              descarregarTexto("ecad-2026-12-08.exp", ultimoExp)
            }
          >
            <Icone nome="download" tamanho={18} />
            Descarregar .exp
          </button>
        )}
        {ultimoCsv && (
          <button
            type="button"
            className="botao"
            onClick={() =>
              descarregarTexto(
                "ecad-2026-12-08.csv",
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
