# Relatórios — Record It!

> O que o Record It! emite, a partir de quê, e com que limites. Para a
> arquitetura geral, ver `docs/ARQUITETURA.md`. Para o primeiro uso,
> ver `docs/EXECUCAO.md` §4.

---

## 1. Princípio — o relatório nasce do log

Os três relatórios nascem do **log de execução do Play It!** (fonte da
verdade), cruzado com o **cadastro** (ID3 guardada no cadastro +
SHA-256) e com a **gravação** (prova em áudio com timestamp). A grade
planeada **não** é fonte de relatório: a grade diz o que devia tocar;
o log diz o que tocou (guia §6.3).

Se uma camada discordar — ficheiro em falta no horário, ficheiro
alterado desde o cadastro (hash diferente), silêncio no ar — o
relatório **assinala a divergência em vez de a esconder**.

No scaffold, os botões usam os dados de exemplo de
`fixtures/log-exemplo.csv`. No v1, leem o `PlayLog` do `radio-core`.

---

## 2. Relatório de auditoria — agregado por ficheiro (CSV)

É o relatório de auditoria da emissora: uma linha por ficheiro
(música, spot, vinheta, …) que foi ao ar no período do log, com o
nome do ficheiro, os identificadores ID3 guardados no cadastro, o
código, o número de veiculações e os horários de cada uma.

### 2.1 Colunas

| Coluna | Origem |
|---|---|
| `ficheiro` | Nome do ficheiro (cadastro; vazio quando o item não está cadastrado) |
| `titulo` | Cadastro (ID3 guardada no cadastro); sem cadastro, o título do log |
| `artista` | Cadastro (ID3 guardada no cadastro); sem cadastro, o artista do log |
| `codigo` | Código do item no mapa/cadastro |
| `veiculacoes` | Número de veiculações no período (só as que foram mesmo ao ar) |
| `primeira_veiculacao` | Data/hora da primeira veiculação (ISO 8601, `started_at` do log) |
| `ultima_veiculacao` | Data/hora da última veiculação |
| `horarios` | Datas/horas de todas as veiculações, separadas por `;` |

### 2.2 Exemplo

```csv
ficheiro,titulo,artista,codigo,veiculacoes,primeira_veiculacao,ultima_veiculacao,horarios
musica-a.mp3,Música A,Artista A,55,3,2026-12-08T06:00:00-03:00,2026-12-08T08:00:00-03:00,2026-12-08T06:00:00-03:00;2026-12-08T07:00:00-03:00;2026-12-08T08:00:00-03:00
spot-b.mp3,Spot B,Anunciante B,23,1,2026-12-08T06:05:00-03:00,2026-12-08T06:05:00-03:00,2026-12-08T06:05:00-03:00
```

Campos com vírgula, aspas ou quebra de linha seguem a RFC 4180
(aspas duplicadas). Só entram as execuções que foram mesmo ao ar —
itens saltados, excluídos ou cortados antes de ir ao ar não contam.

### 2.3 Como gerar (resumo)

Aba **Relatórios** → colar o CSV do log de execução do Play It!
(comando `motor_log_csv`) → **"Auditoria por ficheiro (CSV)"** →
**"Descarregar .csv"** (`relatorio-auditoria.csv`). O relatório é
gerado pelo `radio-core` (`relatorio_auditoria_csv`, a partir do
log + cadastro) — ver `docs/EXECUCAO.md` §4.3.

Os relatórios por execução (uma linha por veiculação, para
conferência na planilha) continuam disponíveis na mesma aba:
**"Músicas (CSV)"**, **"Spots veiculados (CSV)"** e **"Músicas
por execução (CSV)"**.

### 2.4 Exportação `.exp` — em pausa (decisão da emissora, 08/12/2026)

> **A exportação `.exp` é desnecessária por enquanto e está fora
> do âmbito de entrega.** O relatório de auditoria é o CSV simples
> desta secção.

O que isto significa, na prática:

- A UI do Record It! **não oferece** nenhum botão de exportar
  `.exp` nem de descarregar `.exp`.
- O código de validação do `.exp` continua guardado no
  `radio-core` (`ecad.rs`: `validate_ecad_record` +
  `to_exp_line`, que devolve `Err` de propósito enquanto o layout
  não for confirmado) e o comando `gerar_relatorio_ecad` continua
  registado no backend — para o dia em que a emissora voltar a
  precisar dele. Não apagar.
- Se um dia a exportação voltar: confirmar o layout real com um
  `.exp` aceite anteriormente pela emissora, registá-lo em
  `docs/FORMATO-ECAD.md` (radio-core) e só depois voltar a
  oferecer o botão — com teste contra um `.exp` real. Nunca editar
  um `.exp` à mão para "fazer passar".

---

## 3. Comprovante de veiculação de spots (anunciante)

### 3.1 Conteúdo (trabalho futuro)

O comprovante completo — por cada veiculação de um spot — tem:

| Campo | Para quê |
|---|---|
| Cliente | Quem pagou |
| Spot (código + título) | O que foi veiculado |
| Data/hora de cada veiculação | Quando foi ao ar |
| Duração | Quanto tempo foi ao ar |
| Ficheiro de gravação correspondente | A prova em áudio (ex.: `2026-12-08_06-00-00_mix.mp3`) |
| Timestamp dentro do ficheiro | O segundo exato (ex.: `06:00:08` → `00:00:08` dentro do corte das 06h) |
| SHA-256 da gravação | Para o anunciante verificar o ficheiro recebido |

**Ainda não existe.** Exige cruzar o log de execução com os
contratos (para saber o cliente de cada spot) e com as gravações
(para saber o ficheiro e o timestamp), e o log ainda não tem
cliente nem ficheiro de gravação. Os comandos que geravam um
"comprovante" e um "relatório de conferência" a partir de dados de
exemplo inventados (`gerar_comprovante_csv`,
`gerar_relatorio_csv`, `COMPROVANTE_EXEMPLO`, `ECAD_EXEMPLO`)
foram **removidos** (C1/C11, bateria v0.2.0-beta.1): nenhum
relatório desta tela inventa dados — um comprovante com dados
falsos podia ser enviado a um anunciante.

### 3.2 O que existe hoje

O relatório **"Spots veiculados (CSV)"** (aba **Relatórios**,
secção "Relatórios a partir do log do Play It!") prova as
veiculações a partir do log, com o código, o título e o **hash do
ficheiro** — mas **sem cliente**. Serve para conferência interna;
**não é um comprovante para enviar ao anunciante**.

### 3.3 Formatos (quando o comprovante existir)

- **CSV** — com o conteúdo completo do comprovante (cliente,
  spot, veiculações, ficheiro de gravação + timestamp + SHA-256).
- **PDF** — TODO. Falta decidir a biblioteca de geração de PDF e o
  layout do documento (cabeçalho da emissora, tabela de veiculações,
  hash da gravação, assinatura). Ver `docs/ARQUITETURA.md` §7,
  item 5.

---

## 4. Log do dia / auditoria (CSV + linha do tempo)

### 4.1 Conteúdo

Tudo o que foi ao ar, com:

- Data/hora de início e fim, tipo (música, comercial, vinheta, hora
  certa, texto, trilha), código, título, artista/cliente;
- **Origem**: programado / manual / sorteio / emergência;
- **Operador** (quem estava no ar — login individual, guia §11.3);
- **Foi ao ar** (sim/não) e motivo do corte, se houve;
- **Divergências**: ficheiro em falta, hash alterado desde o cadastro,
  silêncio detetado.

### 4.2 Formatos

- **CSV** — `fixtures/log-exemplo.csv` mostra o formato (colunas
  `started_at,ended_at,track_code,title_snapshot,artist_snapshot,
  sha256_snapshot,item_type,origin,operator,aired,cut_reason` — as
  colunas reais do `PlayLog` do `radio-core`, lidas de volta por
  `PlayLog::from_csv`). Os SHA-256 do fixture são fictícios
  (padrões a1…/b2…), só para demonstrar o formato; um log real traz
  o SHA-256 do cadastro de cada ficheiro.
- **Linha do tempo interativa** — aba "Linha do tempo": navegar por
  hora, clicar num item do log e saltar para esse segundo do áudio
  (usa o log real do Play It!; não há pesquisa por nome — a lista
  mostra os itens do log por hora).

---

## 5. Hashes — SHA-256 vs MD5

| Hash | Papel | Usar como prova? |
|---|---|---|
| **SHA-256** | **Hash de auditoria.** Padrão atual; colisões intencionais impraticáveis. | **Sim.** É o hash do relatório e do índice de gravações. |
| **MD5** | Compatibilidade com sistemas antigos + deteção de duplicados. | **Não — nunca como prova de integridade.** Há colisões conhecidas e é barato forjá-lo. |

Regras (guia §6.3):

1. **Guardar os dois no cadastro, se possível; se tiver de escolher
   um, escolher o SHA-256.**
2. **Se o ficheiro mudar** (hash diferente do cadastrado), o relatório
   marca `ficheiro alterado desde o cadastro` e mostra o hash antigo
   e o novo.
3. **O hash identifica o ficheiro, não o áudio.** O mesmo spot
   re-exportado com outro bitrate tem outro hash; o mesmo áudio com
   outra tag ID3 também. Para identificar o áudio mesmo com re-encode,
   a solução correta é **fingerprint acústico (Chromaprint / AcoustID)**
   — fase 2, não MVP. No MVP, hash + log + ID3 chegam para a auditoria
   e (com os contratos e as gravações, ver §3) para o comprovante,
   desde que o acervo não seja re-exportado sem
   recadastro.

### 5.1 Como verificar um hash (operador)

```bash
# Linux
sha256sum Gravacoes/2026-12-08/2026-12-08_06-00-00_mix.mp3
md5sum    Gravacoes/2026-12-08/2026-12-08_06-00-00_mix.mp3
```

```powershell
# Windows (PowerShell)
Get-FileHash Gravacoes\2026-12-08\2026-12-08_06-00-00_mix.mp3 -Algorithm SHA256
Get-FileHash Gravacoes\2026-12-08\2026-12-08_06-00-00_mix.mp3 -Algorithm MD5
```

Ou, dentro do Record It!: aba **Relatórios** → "Auditoria de
ficheiro" → caminho do ficheiro → "Calcular SHA-256 + MD5"
(`calcular_hash`, via `radio_core::track::hash_file`).

---

## 6. ID3 — o que pode (e não pode) confiar

- A **ID3 é metadado declarativo**: pode estar errada, vazia ou
  mentir. Nunca confiar só nela.
- Por isso o cadastro **guarda uma cópia dos campos ID3** no momento
  do registo (título, artista, álbum, género, duração). Se o ficheiro
  for retaggeado depois, o relatório usa o que estava cadastrado
  quando tocou — e assinala a divergência se o hash mudou.
- Um ficheiro sem ID3 (título/artista vazios) **entra no relatório
  de auditoria com os campos vazios** e o nome do ficheiro vazio
  quando não está cadastrado: o operador completa o cadastro para
  o relatório ficar completo.
- Áudio do WhatsApp (`.ogg/.opus`, `.m4a`) importado sem conversão
  manual: o sistema lê duração/ID3 (quando existe), calcula o SHA-256
  e regista — ver guia §11.2. Áudio de WhatsApp quase nunca traz ID3
  útil: o operador completa o título/artista no cadastro.

---

## 7. Retenção e prova (resumo)

- A gravação é prova: **não permitir edição dentro do Record It!**
  (guia §6.5). Não há comando de corte/remoção de trecho — nem no
  scaffold, nem no v1.
- Cada ficheiro de gravação regista o seu próprio SHA-256 num índice
  (`gravacoes.json` / SQLite) **no momento do fecho**, para detetar
  adulteração posterior.
- O comprovante (trabalho futuro, ver §3) incluirá o hash da gravação, para o
  anunciante verificar o ficheiro recebido.
- **Disco cheio:** alertar e parar a gravação nova — nunca apagar
  prova sem confirmação do administrador (guia §6.2).
- **Backup:** copiar `Gravacoes/` + `radio.db` com regularidade.

### 7.1 Limpeza automática e compactação da base

- **Retenção e limpeza automática:** as gravações mais antigas que o
  período de retenção definido pelo operador (em dias, mínimo 1 dia,
  omissão 90) são apagadas automaticamente ao iniciar a gravação, e
  também a pedido pelo botão **"Limpar gravações antigas agora"**
  (com confirmação). A limpeza nunca apaga o segmento em gravação e
  indica quantos ficheiros e quantos MB foram removidos. A limpeza
  apaga ficheiros inteiros — nunca edita uma gravação.
- **Índice e compactação:** o índice das gravações é a base SQLite
  `<pasta>/radio.db` (tabela `segmentos`: ficheiro, início, fim,
  formato, bitrate, SHA-256, tamanho), (re)indexada sempre que uma
  gravação para e antes de cada compactação. O botão **"Compactar
  base de dados"** corre `VACUUM` + `ANALYZE` e mostra o tamanho
  antes e depois. O índice usa o `rusqlite` embutido (SQLite na
  própria app) — não é preciso instalar o executável `sqlite3`.
- **Arquivo e escuta:** a aba **Arquivo** pesquisa as gravações por
  data e hora, reproduz um segmento a partir de um timestamp exato e
  exporta a lista em CSV (nome, caminho, início, tamanho,
  modificado). Ouvir nunca altera a gravação.
