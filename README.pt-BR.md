# Breathbar

> Seu Mac está sem fôlego? O Breathbar te conta — em palavras simples — direto da barra de menus.

*[Read in English](README.md)*

O Breathbar é um app gratuito e de código aberto para a barra de menus do macOS,
feito para quem só quer saber:

- **Por que meu Mac está lento agora?** — e qual app é o culpado.
- **Estou prestes a ficar sem espaço?** — antes de acontecer, não depois.

O Monitor de Atividade só responde a essas perguntas se você já sabe ler gráficos
de pressão de memória, porcentagens de CPU por núcleo e 400 nomes de processos
misteriosos. O Breathbar faz essa leitura por você e entrega um **veredito**, os
**motivos** e **uma ação honesta**.

> [!NOTE]
> **Status: completo para a v1.0, aguardando os passos de lançamento do dono.**
> Todos os marcos do [roadmap](docs/roadmap.md) estão implementados, e a
> identidade de assinatura e a chave do atualizador já existem. Faltam as
> verificações finais do dono num Mac real (VoiceOver e as outras checagens
> antes de publicar), a aprovação da revisão de requisitos (O-7) e a
> publicação da v1.0.0.
> Ainda não há app para baixar: a primeira versão pública será a **v1.0.0**.
> O ícone atual é provisório até o definitivo ser desenhado. O projeto é
> construído em público seguindo um [processo guiado por specs](docs/process/spec-driven-development.md).
>
> O Breathbar será sempre gratuito. As versões sairão no GitHub Releases,
> assinadas com o certificado do próprio projeto, mas **sem notarização da
> Apple**. A forma de instalar é **uma linha no Terminal**; baixar à mão também
> funciona, com um comando a mais. Veja o
> [ADR-0011](docs/architecture/decisions/0011-free-distribution-self-signed.md).

<a id="install"></a>
## Instalar

**Disponível a partir da v1.0.0.** Até lá não há versão para instalar, e o
script do Terminal para com "no release published yet".

Você precisa do **macOS 14 Sonoma ou mais novo**, de um Mac com **Apple
silicon** (M1 ou mais novo) e de uma **conta de administrador**. Numa conta
padrão, acrescente `--dir ~/Applications` (abaixo).

**Instale com uma linha no Terminal (recomendado).** Abra o **Terminal**
(Aplicativos › Utilitários), cole esta linha e tecle Return:

```sh
curl -fsSL https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh | bash
```

Prefere ler antes (é curto)?

```sh
curl -fsSLO https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh
less install.sh
bash install.sh
```

O script:

- baixa a versão mais recente e o `SHA256SUMS.txt` dela do GitHub;
- confere o SHA-256 e se o app foi assinado pelo certificado do projeto
  Breathbar, e não instala nada se uma das duas checagens falhar;
- copia o `Breathbar.app` para `/Applications`, garante que ele não tem o
  atributo de quarentena e abre o app;
- não pede senha e nunca roda nada como administrador.

Numa conta padrão (sem administrador), instale na sua própria pasta de
Aplicativos:

```sh
curl -fsSL https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh | bash -s -- --dir ~/Applications
```

**Por que o Terminal?** O Breathbar é gratuito e não tem conta paga de
desenvolvedor da Apple. Por isso ele é assinado com o certificado do próprio
projeto, mas **não é notarizado pela Apple**
([por quê](docs/architecture/decisions/0011-free-distribution-self-signed.md)).
O navegador marca todo download como "baixado da internet" (o atributo de
quarentena). No macOS 27, abrir um app marcado e sem notarização faz o macOS
dizer que ele não foi aberto e **movê-lo para o Lixo**, sem botão "Abrir Mesmo
Assim". O que o script baixa não recebe essa marca, então isso não acontece.
Se preferir não usar o script, [instale à mão](#manual-install).

Se o script parar, ele diz o motivo numa linha, em inglês. A última linha da
tabela é um aviso do macOS, não do script:

| Mensagem | O que fazer |
| --- | --- |
| no release published yet | Ainda não há versão publicada: aguarde a v1.0.0. |
| Breathbar is running | O Breathbar está aberto. Saia dele (painel › Sair do Breathbar) e rode o comando de novo. |
| cannot write to /Applications | Sem permissão para gravar em Aplicativos. Use uma conta de administrador ou acrescente `--dir ~/Applications`. |
| checksum mismatch / not signed by the Breathbar project certificate | O download não bate com o publicado; nada foi instalado. Tente mais tarde; se repetir, [abra uma issue](https://github.com/guilhermeeng99/breathbar/issues). |
| a newer Breathbar is installed | Você já tem uma versão mais nova; nada a fazer. |
| this copy of the installer is not configured yet | Você tem uma cópia antiga do script. Baixe de novo com o comando acima. |
| could not reach GitHub Releases / could not download … | Confira a sua conexão (e proxy ou VPN, se usar) e rode o comando de novo. |
| needs a Mac with Apple silicon / needs macOS 14 Sonoma or later | O Breathbar não roda neste Mac: ele precisa de um chip Apple (M1 ou mais novo) e do macOS 14 Sonoma ou mais novo. |
| … is not Breathbar …; move it away first | Há outro app chamado `Breathbar.app` nessa pasta. Renomeie-o ou mova-o para o Lixo e rode o comando de novo. |
| could not move the old Breathbar.app aside (is it open?) | Saia do Breathbar e rode o comando de novo; a versão antiga foi mantida. |
| warning: could not remove the previous version at … | O Breathbar foi instalado. Mova você mesmo para o Lixo a pasta `.Breathbar.app.old` indicada. |
| macOS: o "Breathbar" não foi aberto, e o app (ou o DMG) foi movido para o Lixo | Ele foi baixado pelo navegador e aberto ainda em quarentena. Não precisa tirá-lo do Lixo: rode a instalação de uma linha acima (ou siga a [instalação manual](#manual-install) desde o passo 1). |

<!-- Opção C, Homebrew: o agente tira o comentário quando o dono criar o tap (SPEC-0023 §3.7, O-8).
Não antes de testar de novo no macOS 27: o Homebrew sempre põe quarentena nos
downloads de cask, então o app sem notarização pode ir para o Lixo (SPEC-0023 §3.11).
**Opção C — Homebrew.**

```sh
brew install --cask guilhermeeng99/tap/breathbar
```

O Homebrew pede para você confiar no tap uma vez. Para desinstalar:
`brew uninstall --cask breathbar` (com `--zap` remove também os ajustes e o
histórico).
-->

<a id="manual-install"></a>
## Instalar à mão (sem o script)

Isto faz à mão o que o script faz. Use o **zip**, não o DMG.

1. No Terminal, numa pasta vazia, baixe `Breathbar_X.Y.Z_aarch64.zip` e
   `SHA256SUMS.txt` da
   [versão mais recente](https://github.com/guilhermeeng99/breathbar/releases/latest)
   com `curl -fLO <link>` (copie cada link da página da versão). Chrome ou
   Firefox também servem. Evite o Safari: por padrão ele extrai o download e
   apaga o zip, e aí o passo 2 não tem o que conferir. Se isso aconteceu, apague
   o que o Safari extraiu e baixe o zip de novo com `curl -fLO`.
2. No Terminal, nessa pasta, confira o download; a linha do zip precisa dizer
   `OK`:

   ```sh
   shasum -a 256 -c SHA256SUMS.txt --ignore-missing
   ```

3. Dê dois cliques no zip para extrair e mova o **Breathbar** para
   **Aplicativos**. **Ainda não abra o app.**
4. Confira se ele foi assinado pelo certificado do projeto. Isto precisa
   mostrar `signature OK` e nenhum erro; se mostrar outra coisa, apague o app e
   pare:

   ```sh
   codesign --verify --strict --deep -R='identifier "io.github.guilhermeeng99.breathbar" and certificate root = H"837aebe81bc46485be5924fcbf434da4593345fa"' /Applications/Breathbar.app && echo 'signature OK'
   ```
5. Tire o atributo de quarentena do Breathbar e só então abra o app em
   Aplicativos:

   ```sh
   xattr -dr com.apple.quarantine /Applications/Breathbar.app
   ```

   Se o macOS perguntar se o Terminal pode modificar apps (Gerenciamento de
   Apps), permita.

Por que o passo 5: o Breathbar é assinado, mas **não é notarizado**, porque a
notarização exige uma conta paga da Apple e o projeto é gratuito. Sem esse
passo, o macOS 27 diz que o Breathbar não foi aberto e o move para o Lixo. O
comando tira a marca de "baixado da internet" só deste app; é a mesma coisa que
o instalador faz. Rode-o só num `Breathbar.app` cujo checksum e assinatura você
conferiu.

**Não** mude a opção "Permitir aplicativos de" em Ajustes do Sistema ›
Privacidade e Segurança, e não desligue o Gatekeeper
(`spctl --master-disable`). Isso diminui a proteção de todos os apps do seu
Mac, e o Breathbar não precisa disso.

Em versões mais antigas do macOS, Ajustes do Sistema › Privacidade e Segurança
pode mostrar um botão **Abrir Mesmo Assim** depois de uma abertura bloqueada.
Não conte com ele: o macOS 27 não mostra nenhum para um app sem notarização.

A versão também tem um DMG com o mesmo app. Se usar o DMG, rode
`xattr -d com.apple.quarantine Breathbar_X.Y.Z_aarch64.dmg` na pasta dele
**antes** de abri-lo (senão o macOS 27 move o DMG para o Lixo), arraste o
Breathbar para Aplicativos, ejete e faça os passos 4 e 5.

<a id="first-launch"></a>
## Primeira abertura

O Breathbar não tem ícone no Dock: procure por ele na **barra de menus**.
Clique no ícone para ver o que está deixando o Mac lento; o resto fica em
**Ajustes**.

Se, em vez disso, o macOS disser que o "Breathbar" não foi aberto e movê-lo
para o Lixo, ele foi aberto ainda em quarentena: veja a última linha da tabela
em [Instalar](#install).

<a id="updates"></a>
## Atualizações

O Breathbar se atualiza sozinho. As atualizações não precisam de nenhum passo
extra nem de aviso do Gatekeeper, e mantêm o Acesso Total ao Disco, porque toda
versão é assinada com o mesmo certificado e o que o próprio Breathbar baixa não
fica em quarentena. Procurar atualizações é o único acesso à internet que o
Breathbar faz (sem telemetria).

Rodar a instalação pelo Terminal de novo também atualiza o Breathbar (saia dele
antes). Se o macOS perguntar se o Terminal pode modificar apps (Gerenciamento
de Apps), permita.

<a id="verify"></a>
## Conferir o download

Opcional, para quem quer ter certeza. Na pasta onde você baixou o zip (ou o
DMG) e o `SHA256SUMS.txt` da versão:

```sh
shasum -a 256 -c SHA256SUMS.txt --ignore-missing
```

Cada arquivo que você tem precisa mostrar `OK`. Para conferir que o app
instalado está íntegro e foi assinado pelo certificado do projeto (use
`~/Applications/Breathbar.app` se instalou com `--dir ~/Applications`):

```sh
codesign --verify --strict --deep -R='identifier "io.github.guilhermeeng99.breathbar" and certificate root = H"837aebe81bc46485be5924fcbf434da4593345fa"' /Applications/Breathbar.app && echo 'signature OK'
```

Precisa mostrar `signature OK` e nenhum erro. O hash
`837aebe81bc46485be5924fcbf434da4593345fa` é o SHA-1 do certificado do
projeto,
[`packaging/macos/breathbar-codesign.cer`](packaging/macos/breathbar-codesign.cer).
`codesign -d -r- /Applications/Breathbar.app` só mostra o requisito gravado na
assinatura (para informação); não o confere.

<a id="uninstall"></a>
## Desinstalar

1. No painel, abra **Ajustes** e desligue **Abrir ao iniciar sessão**. Depois
   escolha **Sair do Breathbar** no painel.
2. Arraste `Breathbar.app` de `/Applications` (Aplicativos), ou de
   `~/Applications` se instalou com `--dir ~/Applications`, para o Lixo.
3. Opcional, para apagar também os ajustes e o histórico: no Finder, escolha
   **Ir › Ir para a Pasta** e mova para o Lixo cada um destes, se existir:
   - `~/Library/Application Support/io.github.guilhermeeng99.breathbar`
   - `~/Library/Logs/io.github.guilhermeeng99.breathbar`
   - `~/Library/Caches/io.github.guilhermeeng99.breathbar`
   - `~/Library/WebKit/io.github.guilhermeeng99.breathbar`
   - `~/Library/LaunchAgents/io.github.guilhermeeng99.breathbar.plist`
     (só em Macs onde a alternativa de abrir ao iniciar sessão foi usada)
4. Opcional: em **Ajustes do Sistema › Privacidade e Segurança › Acesso Total ao
   Disco**, selecione o Breathbar e clique em **−**. Os ajustes de notificação
   somem junto com o app.

Finder e Lixo, não um comando no Terminal, para que um engano possa ser desfeito.

## Como vai ser

<!-- Capturas do app (SPEC-0023 §3.6), sem comentário no PR de capturas do dono:
![O painel do Breathbar no modo claro: o veredito, os motivos, os apps que mais usam memória e o resumo do armazenamento](docs/images/readme/panel-light-pt-BR.png)
![O painel do Breathbar no modo escuro](docs/images/readme/panel-dark-pt-BR.png)
![O ícone da barra de menus nos três níveis: tudo certo, pesado e crítico, cada um com sua forma](docs/images/readme/menubar-levels.png)
-->

| Onde | O que você vê |
| --- | --- |
| **Barra de menus** | Um ícone discreto quando está tudo bem. Muda de forma e cor só quando o Mac está pesado ou o disco está enchendo. |
| **Passar o mouse** | Um resumo curto: *"Pesado — pouca memória: o Chrome está usando 6,1 GB · 38 GB livres"* |
| **Clicar** | Um painel com o veredito, até três motivos, os apps que mais usam memória/processador (agrupados por app, com ícone) e o que está ocupando o disco. |
| **Notificações** | Raras e úteis: disco quase cheio, lentidão crítica que não passa, ou um app gastando processador em segundo plano. Nada de spam. |

## Princípios

1. **Resposta primeiro, dados depois.** Toda tela começa com uma frase, não com um gráfico.
2. **Interpretar, não despejar números.** "92% de RAM usada" é normal no Mac; o que importa é a *pressão* de memória.
3. **Apps, não processos.** 30 processos "Chrome Helper" são um app só: o Chrome.
4. **Só ações honestas.** Nada de botão falso de "liberar RAM". Nada é apagado automaticamente.
5. **Discreto por padrão, legível sempre.** Letra grande, palavras + formas (nunca só cor), português e inglês.
6. **Privado.** Sem telemetria, sem conta, sem acesso à internet além de checar atualizações.

## Tecnologia

Segue a arquitetura do [Pacebar](https://github.com/ThizeTools/pacebar) / OpenUsage:
**Tauri 2 + Rust** no núcleo, **React 19 + TypeScript + Tailwind 4 + Zustand** na
interface, **Bun + Vite + Vitest** nas ferramentas. Requer **macOS 14 ou mais novo,
Apple Silicon**.

## Documentação

A documentação técnica fica em inglês (padrão de projetos open source) e começa no
[índice](docs/README.md). O app em si tem português do Brasil como primeiro idioma.

## Limitações conhecidas

- **O VoiceOver não abre o painel pelo ícone da barra de menus.** O ícone é
  anunciado (ex.: "Breathbar: Pesado — …"), mas acioná-lo não faz nada.
  Alternativa: abra o Breathbar de novo pelo Finder ou pelo Spotlight, o que
  mostra o painel. Não resolvido na v1.0.
- O ícone do app e o da barra de menus são provisórios até o design definitivo.

## Contribuir

Contribuições são bem-vindas. Leia o [CONTRIBUTING.md](CONTRIBUTING.md) (em
inglês) — em resumo: **nada de código sem spec**.

## Licença

[MIT](LICENSE) © 2026 Guilherme Passos. Projeto independente, sem vínculo com a
Apple, o OpenUsage ou o Pacebar.
