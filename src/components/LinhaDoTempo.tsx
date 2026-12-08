import { useMemo, useState } from "react";

/**
 * Linha do tempo interativa (guia §6.4).
 *
 * Esqueleto funcional: mostra o dia dividido por hora, com os itens do
 * log de execução. Clicar num item do log "salta" para o segundo exato
 * dentro da gravação — neste scaffold o salto é registado no estado
 * (segundo selecionado) e mostrado ao operador; a reprodução real do
 * áudio nesse segundo é trabalho do Prompt 5 (reprodutor com seek),
 * e está marcada como TODO abaixo.
 *
 * Os dados de exemplo abaixo são os mesmos de `fixtures/log-exemplo.csv`.
 * No v1, estes dados vêm do log de execução do Play It!
 * (`radio_core::play_log::PlayLog`), lido através de um comando Tauri.
 */

interface ItemLog {
  hora: string; // "HH:MM:SS" — início da execução
  tipo: "musica" | "comercial" | "vinheta" | "hora_certa";
  codigo: string;
  titulo: string;
  artistaOuCliente: string;
  duracaoSegundos: number;
  ficheiroGravacao: string;
}

const ITENS_EXEMPLO: ItemLog[] = [
  {
    hora: "06:00:00",
    tipo: "vinheta",
    codigo: "VH",
    titulo: "Vinheta de hora",
    artistaOuCliente: "Vinhetas",
    duracaoSegundos: 8,
    ficheiroGravacao: "2026-12-08_06-00-00_mix.mp3",
  },
  {
    hora: "06:00:08",
    tipo: "comercial",
    codigo: "0055",
    titulo: "Spot — Supermercado Bom Preço",
    artistaOuCliente: "Supermercado Bom Preço",
    duracaoSegundos: 30,
    ficheiroGravacao: "2026-12-08_06-00-00_mix.mp3",
  },
  {
    hora: "06:00:38",
    tipo: "comercial",
    codigo: "0023",
    titulo: "Spot — Farmácia Central",
    artistaOuCliente: "Farmácia Central",
    duracaoSegundos: 30,
    ficheiroGravacao: "2026-12-08_06-00-00_mix.mp3",
  },
  {
    hora: "06:01:08",
    tipo: "musica",
    codigo: "1234",
    titulo: "Exemplo de música — Artista Exemplo",
    artistaOuCliente: "Artista Exemplo",
    duracaoSegundos: 214,
    ficheiroGravacao: "2026-12-08_06-00-00_mix.mp3",
  },
  {
    hora: "06:04:42",
    tipo: "musica",
    codigo: "0871",
    titulo: "Outra música de exemplo",
    artistaOuCliente: "Cantora Exemplo",
    duracaoSegundos: 198,
    ficheiroGravacao: "2026-12-08_06-00-00_mix.mp3",
  },
  {
    hora: "06:08:00",
    tipo: "hora_certa",
    codigo: "HC",
    titulo: "Hora certa",
    artistaOuCliente: "HoraCerta",
    duracaoSegundos: 12,
    ficheiroGravacao: "2026-12-08_06-00-00_mix.mp3",
  },
];

const ROTULO_TIPO: Record<ItemLog["tipo"], string> = {
  musica: "Música",
  comercial: "Comercial",
  vinheta: "Vinheta",
  hora_certa: "Hora certa",
};

function segundosDe(hora: string): number {
  const [h, m, s] = hora.split(":").map(Number);
  return h * 3600 + m * 60 + s;
}

export default function LinhaDoTempo() {
  const [selecionado, setSelecionado] = useState<ItemLog | null>(null);
  const [segundoAtual, setSegundoAtual] = useState<number | null>(null);

  const porHora = useMemo(() => {
    const mapa = new Map<number, ItemLog[]>();
    for (const item of ITENS_EXEMPLO) {
      const h = Number(item.hora.slice(0, 2));
      const lista = mapa.get(h) ?? [];
      lista.push(item);
      mapa.set(h, lista);
    }
    return mapa;
  }, []);

  const maxItensPorHora = Math.max(1, ...[...porHora.values()].map((l) => l.length));

  function saltarPara(item: ItemLog) {
    // TODO (Prompt 5): ligar isto ao reprodutor — abrir o ficheiro
    // `item.ficheiroGravacao` e fazer seek para `segundosDe(item.hora)`
    // segundos a partir do início do corte. Neste scaffold, o salto é
    // só registado e mostrado; não há reprodução de áudio ainda.
    setSelecionado(item);
    setSegundoAtual(segundosDe(item.hora));
  }

  return (
    <section className="painel" aria-label="Linha do tempo">
      <h2>Linha do tempo — 08/12/2026</h2>
      <p className="muted">
        Navegue na gravação por hora. Clique num item do log para saltar
        para o segundo exato dentro do ficheiro de gravação (como o
        gravador de linha do tempo de outro sistema de automação,
        guia §6.4).
      </p>

      <div className="linha-tempo" aria-label="Itens por hora">
        {Array.from({ length: 24 }, (_, h) => {
          const itens = porHora.get(h) ?? [];
          const pct = Math.round((itens.length / maxItensPorHora) * 100);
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
                {itens.length === 0
                  ? "sem registo"
                  : `${itens.length} ${itens.length === 1 ? "item" : "itens"}`}
              </span>
            </div>
          );
        })}
      </div>

      <h3>Log de execução (exemplo — ver fixtures/log-exemplo.csv)</h3>
      <table className="tabela">
        <thead>
          <tr>
            <th>Hora</th>
            <th>Tipo</th>
            <th>Código</th>
            <th>Título</th>
            <th>Duração</th>
            <th>Ficheiro de gravação</th>
          </tr>
        </thead>
        <tbody>
          {ITENS_EXEMPLO.map((item) => (
            <tr
              key={`${item.hora}-${item.codigo}`}
              className={`clicavel ${selecionado === item ? "selecionada" : ""}`}
              onClick={() => saltarPara(item)}
              title="Clique para saltar para este segundo na gravação"
            >
              <td className="mono">{item.hora}</td>
              <td>
                <span className={`etiqueta-tipo ${item.tipo.replace("_", "-")}`}>
                  {ROTULO_TIPO[item.tipo]}
                </span>
              </td>
              <td className="mono">{item.codigo}</td>
              <td>
                {item.titulo}
                <br />
                <small>{item.artistaOuCliente}</small>
              </td>
              <td className="mono">{item.duracaoSegundos}s</td>
              <td className="mono">{item.ficheiroGravacao}</td>
            </tr>
          ))}
        </tbody>
      </table>

      {selecionado && segundoAtual !== null && (
        <div className="resultado ok" role="status">
          Salto registado: {selecionado.titulo} ({selecionado.codigo}) —{" "}
          {selecionado.ficheiroGravacao} @ {selecionado.hora} (segundo{" "}
          {segundoAtual} do dia).
          {"\n"}TODO: o reprodutor com seek para este segundo ainda não
          existe (Prompt 5). O ficheiro e o segundo estão corretos; falta
          só a reprodução.
        </div>
      )}

      <p className="muted">
        No v1, esta lista vem do log de execução do Play It! e a pesquisa
        por nome de comercial usa o cadastro (código → cliente/título).
      </p>
    </section>
  );
}
