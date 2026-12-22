# Instalar o Breathbar

*[Read in English](install.md)* · [Voltar ao README](../README.pt-BR.md)

<a id="install"></a>
## Instalar com uma linha no Terminal

Você precisa do **macOS 14 Sonoma ou mais novo**, de um Mac com **Apple
silicon** (M1 ou mais novo) e de uma **conta de administrador**. Numa conta
padrão, acrescente `--dir ~/Applications` (abaixo).

Abra o **Terminal**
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
([por quê](architecture/decisions/0011-free-distribution-self-signed.md)).
O navegador marca todo download como "baixado da internet" (o atributo de
quarentena). No macOS 27, abrir um app marcado e sem notarização faz o macOS
dizer que ele não foi aberto e **movê-lo para o Lixo**, sem botão "Abrir Mesmo
Assim". O que o script baixa não recebe essa marca, então isso não acontece.
Se preferir não usar o script, [instale à mão](#manual-install).

Se o script parar, ele diz o motivo numa linha, em inglês. A última linha da
tabela é um aviso do macOS, não do script:

| Mensagem | O que fazer |
| --- | --- |
| no release published yet | O GitHub não informou a versão mais recente. Tente de novo em alguns minutos. |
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

O Breathbar baixa as versões novas sozinho. Quando houver uma pronta, clique em
**Reiniciar para atualizar** no fim do painel. As atualizações não mostram aviso do
Gatekeeper e mantêm o Acesso Total ao Disco, porque toda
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
[`packaging/macos/breathbar-codesign.cer`](../packaging/macos/breathbar-codesign.cer).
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
