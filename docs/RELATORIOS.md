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

## 2. Relatório ECAD — execução musical (`.exp` + `.csv`)

### 2.1 Conteúdo

| Campo | Origem |
|---|---|
| Data/hora da execução | Log de execução (`play_log.started_at`) |
| Título | Cadastro (ID3 guardada no cadastro) |
| Artista | Cadastro (ID3 guardada no cadastro) |
| Duração | Cadastro / log (`ended_at - started_at`) |
| Álbum | Cadastro (ID3) |
| Género | Cadastro (ID3) |
| Código do item | Cadastro (código numérico do acervo) |
| SHA-256 do ficheiro | Cadastro (hash calculado no registo) |

### 2.2 Formatos

- **`.exp`** — o ficheiro a enviar ao ECAD. Gerado no backend pelo
  `radio-core`: cada registo é validado com `validate_ecad_record` e
  cada linha é gerada com `to_exp_line`. Se **qualquer** registo falhar
  na validação, o relatório **não é emitido** — o erro indica o
  registo e o motivo.
- **`.csv`** — o mesmo conteúdo, para conferência na planilha antes de
  enviar. Gerado localmente em Rust puro (RFC 4180). Nunca é o ficheiro
  a enviar ao ECAD — é só conferência.

### 2.3 ⚠️ AVISO — layout `.exp` a confirmar com o ECAD

> **O layout real do ficheiro `.exp` ainda precisa de ser confirmado
> com o ECAD — ou com um `.exp` real da emissora — antes de se
> considerar o exportador pronto.**

O que isto significa, na prática:

- Este scaffold **não inventou nenhum layout definitivo**. O comando
  `gerar_relatorio_ecad` delega integralmente no `radio-core`
  (`validate_ecad_record` + `to_exp_line`); o layout que vale é o que
  o core validar.
- O Áudio Master (referência) gera o `.exp` "nos requisitos técnicos
  exigidos pelo ECAD" e com **validação de layout antes de exportar** —
  é esse o comportamento copiado aqui: validar primeiro, exportar
  depois, e falhar com erro claro se o layout não passar.
- **Antes de enviar o primeiro `.exp` real:** confirmar com o ECAD
  (ou comparar com um `.exp` aceite anteriormente pela emissora) e,
  se for preciso, ajustar o `radio-core` — nunca editar o `.exp` à
  mão para "fazer passar". Se o layout mudar, a mudança é no core,
  com teste, não no ficheiro gerado.
- Existe um documento reservado para o layout confirmado no projeto
  (`docs/formato-ecad.md`, na raiz do projeto) — é lá que o layout
  confirmado deve ser registado quando existir.

### 2.4 Como gerar (resumo)

Aba **Relatórios** → "Gerar relatório ECAD (.exp)" → conferir o
conteúdo no painel → "Descarregar .exp". Detalhe passo a passo em
`docs/EXECUCAO.md` §4.3.

---

## 3. Comprovante de veiculação de spots (anunciante)

### 3.1 Conteúdo

Por cada veiculação de um spot:

| Campo | Para quê |
|---|---|
| Cliente | Quem pagou |
| Spot (código + título) | O que foi veiculado |
| Data/hora de cada veiculação | Quando foi ao ar |
| Duração | Quanto tempo foi ao ar |
| Ficheiro de gravação correspondente | A prova em áudio (ex.: `2026-12-08_06-00-00_mix.mp3`) |
| Timestamp dentro do ficheiro | O segundo exato (ex.: `06:00:08` → `00:00:08` dentro do corte das 06h) |
| SHA-256 da gravação | Para o anunciante verificar o ficheiro recebido |

Exemplo (dos dados de exemplo):

```text
2026-12-08T06:00:08 | 0055 | Spot — Supermercado Bom Preço | 30 s |
2026-12-08_06-00-00_mix.mp3 @ 00:00:08 | SHA-256: c3c3…c3
```

### 3.2 Formatos

- **CSV** — já implementado (`gerar_comprovante_csv` → "Descarregar
  comprovante .csv"). Tem o conteúdo completo do comprovante.
- **PDF** — TODO. Falta decidir a biblioteca de geração de PDF e o
  layout do documento (cabeçalho da emissora, tabela de veiculações,
  hash da gravação, assinatura). O CSV já cobre o conteúdo; o PDF é
  apresentação. Ver `docs/ARQUITETURA.md` §7, item 5.

### 3.3 Como gerar (resumo)

Aba **Relatórios** → secção "Veiculação de spots" → "Gerar
comprovante (CSV)" → "Descarregar comprovante .csv". Enviar ao
anunciante junto com o ficheiro de gravação.

---

## 4. Log do dia / auditoria (CSV + linha do tempo)

### 4.1 Conteúdo

Tudo o que foi ao ar, com:

- Data/hora de início e fim, tipo (música, comercial, vinheta, hora
  certa, temperatura, texto, trilha), código, título, artista/cliente;
- **Origem**: programado / manual / excluído (igual aos "Blocos
  Executados" do Áudio Master);
- **Operador** (quem estava no ar — login individual, guia §11.3);
- **Foi ao ar** (sim/não) e motivo do corte, se houve;
- **Divergências**: ficheiro em falta, hash alterado desde o cadastro,
  silêncio detetado.

### 4.2 Formatos

- **CSV** — `fixtures/log-exemplo.csv` mostra o formato (colunas
  `hora_inicio,hora_fim,tipo,codigo,titulo,artista_ou_cliente,album,
  duracao_segundos,ficheiro,sha256,origem,operador,foi_ao_ar`).
- **Linha do tempo interativa** — aba "Linha do tempo": navegar por
  hora, clicar num item do log e saltar para esse segundo do áudio;
  pesquisar comercial pelo nome (v1 — no scaffold a pesquisa ainda
  não existe; a lista é a de exemplo).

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
   — fase 2, não MVP. No MVP, hash + log + ID3 chegam para o ECAD e
   para o comprovante, desde que o acervo não seja re-exportado sem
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
- Um ficheiro sem ID3 (título/artista vazios) **não entra no relatório
  ECAD como válido**: a validação (`validate_ecad_record`) rejeita o
  registo e o operador tem de completar o cadastro antes de gerar.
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
- O comprovante exportado inclui o hash da gravação, para o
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
  antes e depois. O índice precisa do executável `sqlite3` instalado;
  sem ele, os comandos devolvem um erro claro.
- **Arquivo e escuta:** a aba **Arquivo** pesquisa as gravações por
  data e hora, reproduz um segmento a partir de um timestamp exato e
  exporta a lista em CSV (nome, caminho, início, tamanho,
  modificado). Ouvir nunca altera a gravação.
