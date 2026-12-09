# MyIAStudio

Studio de création vidéo par IA, à installer sur ton ordinateur (Windows, macOS, Linux).

Tu décris ta vidéo dans un chat, en joignant si tu veux des vidéos ou des photos d'exemple. L'IA te propose un plan avec le script, le titre, la description et les hashtags. Tu l'ajustes en discutant, puis MyIAStudio :

1. génère la voix (ElevenLabs, OpenAI, ou VoiceStudio, gratuit sur ton ordinateur) ;
2. crée les visuels et les sous-titres ;
3. monte la vidéo et te la montre en aperçu ;
4. une fois la vidéo approuvée, la publie sur YouTube, TikTok et Instagram, tout de suite ou à la date et l'heure choisies.

Pas de serveur ni d'abonnement MyIAStudio : tout tourne en local avec **tes** clés API.

Le **mode gratuit**, activé au départ, n'utilise que des services gratuits ou inclus dans tes forfaits : rien n'est facturé à l'usage. Voir [Mode gratuit](#mode-gratuit).

---

## Sommaire

- [L'application en bref](#lapplication-en-bref)
- [Mode gratuit](#mode-gratuit)
- [Installation](#installation)
- [Premier démarrage](#premier-démarrage)
- [Créer une vidéo](#créer-une-vidéo)
- [Publication sur YouTube, TikTok et Instagram](#publication-sur-youtube-tiktok-et-instagram)
- [Partager avec tes amis](#partager-avec-tes-amis)
- [Développement](#développement)
- [Publier une nouvelle version](#publier-une-nouvelle-version)
- [Confidentialité](#confidentialité)
- [Dépannage](#dépannage)

---

## L'application en bref

| Écran | À quoi il sert |
|---|---|
| **Studio** | Le chat avec l'IA à gauche, l'aperçu de la vidéo à droite. Le bouton image, à gauche du champ de saisie, ajoute des vidéos, photos, sons ou textes d'exemple ; tu peux aussi les glisser dans la fenêtre. La roue dentée, en bas, ouvre les paramètres. |
| **Dashboard** | Les vidéos approuvées après l'aperçu, avec leur description, leurs hashtags et leur état sur chaque réseau. Le bouton **Publier** les envoie ou les programme. |
| **YouTube, TikTok, Instagram** | Une page par réseau, en trois étapes : les clés API de ton application développeur (avec le guide pour les obtenir), ton compte, puis les publications à venir et passées. |
| **VoiceStudio** | Tout VoiceStudio, utilisable seul, sans projet vidéo : faire lire un texte, cloner ou concevoir une voix, fabriquer un livre audio, doubler une vidéo, transcrire, changer de voix, créer des effets sonores, nettoyer un enregistrement et comparer deux voix. Voir [L'onglet VoiceStudio](#longlet-voicestudio). |
| **Paramètres** | Tout en haut, l'interrupteur **Mode gratuit**. Puis, pour chaque étape (voix, vidéo, sous-titres, script et idée de vidéo) : le choix de l'IA et du modèle. Une clé API n'est demandée que si l'IA choisie en a besoin. Le reste est rangé dans **Plus de réglages**. |

### L'IA du chat
- Elle propose un plan complet : titre, scènes (narration, visuel, texte à l'écran), format, durée et langue.
- Elle écrit en même temps la **description et les hashtags** de la publication. Chacun a son bouton **Copier**, et **Autre description et hashtags** en propose d'autres.
- Elle tient compte de tes exemples. Gemini regarde directement les vidéos ; avec Claude ou GPT, MyIAStudio envoie des images extraites de la vidéo et la transcription du son.
- Si ta demande est floue, elle pose une ou deux questions avant de proposer un plan.
- Chaque message peut faire évoluer le plan : « rends le titre plus accrocheur », « passe en horizontal », « ajoute une scène sur… ». À la génération suivante, seules les scènes modifiées sont refaites.

### Les IA possibles

| Étape | Choix possibles |
|---|---|
| Script et idée de vidéo | Claude (Anthropic), GPT (OpenAI) ou Gemini (Google) |
| Voix | ElevenLabs, avec plusieurs comptes et bascule automatique quand les crédits d'un compte sont épuisés, OpenAI (gpt-4o-mini-tts, tts-1), ou VoiceStudio : gratuit, sur ton ordinateur, avec voix clonées, voix créées sur description et voix prêtes à l'emploi |
| Vidéo | Images IA animées (Gemini / Imagen, OpenAI), vidéos IA (Google Veo, fal.ai : Kling, Hailuo, Seedance, Wan...), vidéos libres de droits Pexels, ou tes propres fichiers |
| Sous-titres | Mot à mot, synchronisés sur la voix (gratuit), ou transcrits par OpenAI Whisper, ElevenLabs Scribe ou VoiceStudio (sur ton ordinateur) |

En [mode gratuit](#mode-gratuit), activé au départ, seuls les choix gratuits ou inclus dans un forfait sont possibles.

### Montage
- FFmpeg assemble les scènes : effet Ken Burns sur les images, voix, musique de fond optionnelle et sous-titres gravés (mot prononcé surligné).
- Formats : 9:16 (Shorts, TikTok, Reels), 16:9 ou 1:1.

### L'onglet VoiceStudio
Il reprend l'organisation de l'application VoiceStudio et s'utilise seul, sans projet vidéo. Pas encore installé ? L'onglet propose de l'installer en un clic. Ensuite, MyIAStudio le démarre tout seul quand tu ouvres l'onglet : voir [Voix](#2-voix).

| Rubrique | Ce qu'elle fait |
|---|---|
| **Parler** | Un texte lu avec une de tes voix ou une voix du moteur. L'historique garde toutes les lectures : réécouter, mettre en favori, reprendre le texte, enregistrer le fichier. |
| **Livre audio** | Un long texte, ou un livre importé (EPUB, PDF, TXT), lu chapitre par chapitre. Le livre est fabriqué en M4B (avec chapitres) ou en MP3. |
| **Doublage** | Une vidéo redite dans une autre langue, avec la voix de chaque personne. La musique et les bruits sont gardés. |
| **Mes voix** | Écouter, renommer ou supprimer tes voix, les essayer dans Parler, ou choisir celle de tes vidéos. |
| **Cloner une voix** | Une voix imitée d'après 10 à 30 secondes d'enregistrement. Uniquement ta voix, ou celle d'une personne qui a donné son accord. |
| **Concevoir une voix** | Une voix fabriquée d'après une description : trois versions à écouter, tu gardes celle qui te plaît. |
| **Galerie de voix** | Des centaines de voix prêtes à l'emploi, à écouter puis à ajouter à tes voix. |
| **Transcrire** | Le texte minuté d'une vidéo ou d'un enregistrement, avec les personnes qui parlent si tu veux. Copie, ou enregistrement en .txt, .srt ou .vtt. |
| **Changeur de voix** | Les mêmes paroles redites avec une autre voix. Une vidéo revient avec la nouvelle voix. |
| **Effets sonores** | Un bruitage ou une ambiance fabriqués d'après une description. |
| **Nettoyer un son** | Garde la voix, retire la musique et le bruit de fond. Idéal avant un clonage. |
| **Comparer** | Le même texte dit par deux voix ou deux moteurs, pour garder le meilleur. |

- Un lecteur en bas de l'onglet lit chaque résultat. Le bouton de téléchargement l'enregistre où tu veux.
- Les livres audio et les doublages se fabriquent en arrière-plan. Tu peux changer de page ou d'onglet : leur avancement reste affiché dans la barre de gauche, et une notification arrive à la fin.
- Ils sont rangés dans le dossier des vidéos, sous `VoiceStudio/Livres audio` et `VoiceStudio/Doublages`. Le bouton **Dossier des fichiers** l'ouvre.
- **Effets sonores** : il faut une carte graphique NVIDIA et le modèle d'effets sonores installé dans VoiceStudio.
- **Garder la façon de parler** (changeur de voix, toujours actif pour une vidéo) : il faut le moteur CosyVoice installé dans VoiceStudio.
- **Traduction des doublages** : « IA de MyIAStudio » utilise l'IA choisie pour le script, donc sa clé API. « VoiceStudio » traduit sur ton ordinateur.

---

## Mode gratuit

Activé au départ, tout en haut des **Paramètres**. MyIAStudio n'utilise alors que des services gratuits ou inclus dans tes forfaits : aucun service facturé à l'usage (crédits d'API) n'est appelé.

| Étape | En mode gratuit |
|---|---|
| Script et idée de vidéo | Gemini, gratuit avec une clé Google AI Studio (voir plus bas) |
| Voix | VoiceStudio (gratuit, sur ton ordinateur) ou ElevenLabs, sans jamais dépasser les crédits de ton forfait |
| Vidéo | Vidéos Pexels (gratuites) ou tes propres vidéos et images |
| Sous-titres | Synchronisés sur la voix |
| Analyse des exemples | Gemini, ou VoiceStudio pour transcrire le son |

Jamais appelés : Claude, GPT, la voix et la transcription d'OpenAI (Whisper), les images IA (OpenAI, Gemini, Imagen), les vidéos IA (Veo, fal.ai) et ElevenLabs Scribe.

- **Double sécurité** : dans les Paramètres, les options payantes sont marquées « payant » et grisées. Et si un projet garde un ancien réglage payant, MyIAStudio ne l'appelle pas : il passe à une option gratuite en l'écrivant dans le journal de la vidéo, ou s'arrête et t'indique quoi choisir (pour la voix, il ne change jamais de voix sans toi).
- **ElevenLabs** : avant chaque voix, MyIAStudio relit les crédits restants du compte et ne les dépasse jamais. Un compte dont les crédits ne peuvent pas être lus n'est pas utilisé. Dans ElevenLabs, laisse aussi la recharge automatique (« Auto Top Up ») désactivée : sans elle, l'utilisation s'arrête à 0 crédit au lieu d'être facturée.
- **Gemini** : crée la clé sur https://aistudio.google.com/apikey, dans un projet **sans facturation** (c'est le cas tant que tu n'actives pas la facturation dans AI Studio). Au-delà du quota gratuit, Google refuse la demande au lieu de la facturer : réessaie plus tard. Les images IA de Gemini et Veo ne font pas partie de l'offre gratuite.
- **Couper le mode gratuit** : décoche l'interrupteur, puis confirme. Les options marquées « payant » deviennent possibles et sont facturées à l'usage par leur fournisseur.

### Mon abonnement Claude Pro
Claude Pro s'utilise sur claude.ai, dans les applications Claude et dans Claude Code. Anthropic ne permet pas à une autre application, comme MyIAStudio, de se servir de ton abonnement : il faut une clé API. Or l'API Claude est facturée à part, à l'usage, même avec Pro, car le forfait Pro n'inclut aucun crédit d'API. Le mode gratuit n'appelle donc jamais Claude.

Astuce : écris ton script avec Claude sur claude.ai, puis colle-le dans le chat du Studio. L'IA garde ta narration mot pour mot : elle la découpe en scènes, puis ajoute les visuels, le texte à l'écran, la description et les hashtags.

### Claude et la vidéo
Claude écrit le script, mais il n'a pas de modèle qui fabrique des images ou des vidéos : il n'est donc pas proposé dans la ligne **Vidéo**. Claude Motion (en bêta, forfaits Team et Enterprise) anime du texte et des graphiques avec du code dans une conversation Claude, puis exporte une vidéo MP4. Il s'utilise dans l'application Claude, pas depuis une autre application.

---

## Installation

Les installateurs sont sur la page **Releases** de ce dépôt. Le dépôt est privé : il faut y avoir été invité.

### Windows
1. Télécharge `MyIAStudio_x.y.z_x64-setup.exe` et lance-le. L'installation ne demande pas de droits administrateur.
2. Si Windows affiche « Windows a protégé votre ordinateur », clique sur **Informations complémentaires** puis **Exécuter quand même**. Ce message s'affiche parce que l'application n'est pas signée par un certificat payant.

### macOS
1. Télécharge le bon fichier :
   - `MyIAStudio_x.y.z_aarch64.dmg` pour un Mac Apple Silicon (M1, M2, M3, M4...) ;
   - `MyIAStudio_x.y.z_x64.dmg` pour un Mac Intel.
2. Ouvre le `.dmg` et glisse MyIAStudio dans **Applications**.
3. Au premier lancement, macOS affiche : « Apple n'a pas pu confirmer que « MyIAStudio » ne contenait pas de logiciel malveillant… ». C'est normal : l'application n'est pas notarisée par Apple, ce qui demande un compte développeur payant. Pour l'autoriser :
   1. Clique sur **Terminé**, pas sur « Placer dans la corbeille ».
   2. Ouvre **Réglages Système → Confidentialité et sécurité** et descends jusqu'à la section **Sécurité**.
   3. À côté de « MyIAStudio a été bloqué… », clique sur **Ouvrir quand même**. Confirme avec ton mot de passe ou Touch ID, puis clique encore sur **Ouvrir quand même**.

   Le bouton reste disponible environ une heure après la tentative d'ouverture. Passé ce délai, relance l'application puis retourne dans les réglages. Il faut refaire ces étapes après chaque nouvelle version téléchargée.
4. Autre solution, valable aussi si macOS indique que l'application est « endommagée » : lance une fois cette commande dans le Terminal, puis rouvre l'application.

```bash
xattr -cr /Applications/MyIAStudio.app
```

### Linux
- Utilise l'AppImage, le `.deb` ou le `.rpm`.
- Il faut FFmpeg : celui de ta distribution, ou le bouton **Paramètres → Plus de réglages → FFmpeg → Télécharger**.

---

## Premier démarrage

Compte environ 10 minutes, hors publication. Tout se règle dans **Paramètres** : la roue dentée en bas du Studio.

### 1. Script et idée de vidéo
En [mode gratuit](#mode-gratuit), activé au départ, c'est **Gemini** : crée une clé sur https://aistudio.google.com/apikey, puis colle-la. Mode gratuit coupé, tu peux aussi choisir Claude ou GPT.

> ⚠️ Un abonnement ChatGPT Plus, Claude Pro ou Gemini Advanced **ne fonctionne pas** ici : il faut une **clé API**. Celles de Claude et de GPT sont facturées à l'usage (pour le texte, une vidéo coûte en général quelques centimes). Celle de Gemini a une offre gratuite.

| Fournisseur | Sert à | Prix | Où obtenir la clé |
|---|---|---|---|
| Google Gemini | Chat et scripts, analyse des vidéos d'exemple, images IA, vidéos Veo | Texte et analyse : gratuits dans un projet sans facturation. Images et Veo : payants | https://aistudio.google.com/apikey |
| Pexels | Vidéos réelles libres de droits | Gratuit | https://www.pexels.com/api/ |
| Anthropic (Claude) | Chat et scripts | Payant à l'usage | https://console.anthropic.com/settings/keys |
| OpenAI (GPT) | Chat et scripts, voix, images IA, transcription Whisper | Payant à l'usage | https://platform.openai.com/api-keys |
| fal.ai | Vidéos IA (Kling, Hailuo, Seedance, Wan...) et images Flux | Payant à l'usage | https://fal.ai/dashboard/keys |

- **Gemini** est le plus polyvalent : il a une offre gratuite et regarde les vidéos d'exemple.
- Chaque clé est vérifiée dès qu'elle est enregistrée.

### 2. Voix
- **ElevenLabs** : crée une clé sur https://elevenlabs.io/app/settings/api-keys avec les accès **Text to Speech**, **Voices (lecture)** et **User (lecture)**. Ajoute **Speech to Text** si tu utilises Scribe pour les sous-titres. Colle-la dans la ligne **Voix**, puis choisis ta voix et écoute-la avec ▶ (l'écoute ne consomme pas de crédits). En mode gratuit, MyIAStudio ne dépasse jamais les crédits de ton forfait.
- **Ajouter un compte de secours** enchaîne plusieurs comptes : quand l'un n'a plus de crédits, le suivant prend le relais tout seul.
- **OpenAI** (payant à l'usage, mode gratuit coupé seulement) : la même clé que pour GPT. Les sous-titres sont alors synchronisés grâce à Whisper.
- **VoiceStudio** : gratuit et sans clé, les voix sont fabriquées sur ton ordinateur (Windows, Linux, ou Mac avec puce Apple).
  1. Dans **Paramètres → Voix**, choisis **VoiceStudio**, puis clique sur **Installer VoiceStudio** (le même bouton est dans l'onglet VoiceStudio). MyIAStudio télécharge la dernière version officielle sur GitHub (environ 200 Mo), vérifie son empreinte, puis l'installe :
     - Mac : dans Applications ;
     - Windows : pour ton compte seulement, sans droits administrateur ;
     - Linux : dans `~/.local/bin`.
  2. La fenêtre de VoiceStudio s'ouvre : termine sa configuration, une seule fois (ses options et un moteur de voix à télécharger).
  3. C'est tout : quand MyIAStudio a besoin d'une voix, il démarre VoiceStudio tout seul, en arrière-plan et sans fenêtre. « VoiceStudio prêt » s'affiche. VoiceStudio s'arrête de lui-même après 10 minutes sans travail.
  4. Choisis le moteur et la voix, puis écoute un essai avec ▶.

  Déjà installé depuis https://voicestudio.sh/fr/ ? MyIAStudio le trouve tout seul. Les mises à jour se font dans VoiceStudio lui-même. Sur un Mac Intel, VoiceStudio ne sait pas fabriquer les voix : garde ElevenLabs ou OpenAI.

  Les boutons sous la ligne Voix donnent accès au reste :
  - **Cloner une voix** : 10 à 30 secondes d'enregistrement (audio ou vidéo), une seule personne qui parle, sans musique. Uniquement ta voix, ou celle d'une personne qui a donné son accord.
  - **Créer une voix** : décris-la (genre, âge, hauteur, accent, voix chuchotée), sans enregistrement.
  - **Voix prêtes à l'emploi** : une bibliothèque de voix à écouter, puis à ajouter en un clic.
  - **Gérer mes voix** : écouter, renommer ou supprimer tes voix.

  Dans **Plus de réglages** :
  - la vitesse de lecture ;
  - **Démarrer VoiceStudio tout seul** (activé au départ) : décoche-le pour le démarrer toi-même avec le bouton **Démarrer VoiceStudio** ;
  - la **voix de secours ElevenLabs** : si VoiceStudio n'est pas lancé au moment de générer, elle lit toute la vidéo, pour ne jamais mélanger deux voix ;
  - l'adresse et la clé d'accès, seulement si VoiceStudio tourne sur un autre ordinateur.

  VoiceStudio est bien plus rapide avec une carte graphique. Pour une voix française très naturelle, le clonage donne en général le meilleur résultat.

> ⚠️ **À savoir sur les comptes gratuits.** ElevenLabs interdit de créer plusieurs comptes gratuits pour cumuler les crédits. Ses systèmes détectent cet usage (« unusual activity ») et peuvent couper l'offre gratuite de tous les comptes concernés. L'offre gratuite est aussi réservée à un usage **non commercial** et demande de citer ElevenLabs. Pour des vidéos monétisées, prends un abonnement payant. Le multi-comptes sert alors à enchaîner plusieurs comptes payants, ou des comptes prêtés par des amis.

### 3. Vidéo
En mode gratuit : **Pexels** (clé gratuite sur https://www.pexels.com/api/) ou tes propres vidéos et images. Mode gratuit coupé, commence avec les **images IA animées** (Gemini ou OpenAI) : les vidéos IA (Veo, Kling...) coûtent nettement plus cher. Claude n'est pas proposé ici : voir [Claude et la vidéo](#claude-et-la-vidéo).

### 4. FFmpeg
- Windows et macOS : FFmpeg est déjà inclus.
- Linux : **Plus de réglages → FFmpeg → Télécharger** si besoin.

---

## Créer une vidéo

1. Dans le **Studio**, décris ta vidéo : sujet, réseau, durée, ton... Joins si tu veux des vidéos ou des photos d'exemple, avec le bouton image ou en les glissant dans la fenêtre.
2. L'IA répond avec un **plan** : titre, scènes, description et hashtags. Demande des changements dans le chat jusqu'à ce qu'il te plaise.
3. Clique sur **Générer la vidéo**, à droite. La progression s'affiche dans l'aperçu.
4. Regarde l'**aperçu**. Au besoin, **Refaire** régénère la voix ou les visuels. Tu peux aussi demander une modification dans le chat, puis cliquer sur **Mettre à jour la vidéo**.
5. Clique sur **Approuver la vidéo** : elle arrive dans le **Dashboard**.
6. Dans le Dashboard, clique sur **Publier** :
   - choisis les comptes ;
   - vérifie le titre, la description et les hashtags (identiques partout par défaut, ou spécifiques à une plateforme) ;
   - choisis « tout de suite » ou une date.

**Historique**, en haut du chat, rouvre une ancienne conversation ; **Nouvelle vidéo** en commence une autre.

**Version dans une autre langue** : dans le Dashboard, le menu **…** d'une vidéo la refait dans une autre langue.
- L'IA traduit la voix off, les textes à l'écran, le titre, la description et les hashtags.
- Les images restent les mêmes ; la voix et les sous-titres sont refaits dans la nouvelle langue, avec la voix choisie dans Paramètres.
- La nouvelle version se fabrique dans une nouvelle conversation du Studio. Regarde-la, puis approuve-la.

Les vidéos sont enregistrées dans **Vidéos/MyIAStudio**, un sous-dossier par vidéo. Le dossier se change dans **Paramètres → Plus de réglages**.

### Adapter l'IA à ta chaîne
- **Paramètres → Plus de réglages → Instructions de l'IA** : modifie les consignes du chat (ton, structure, longueur...). Les variables `{{language}}`, `{{duration}}`, `{{format}}`... sont remplacées automatiquement, et **Rétablir l'original** restaure la version d'origine.
- Pour une seule vidéo, dis-le simplement dans le chat.

---

## Publication sur YouTube, TikTok et Instagram

MyIAStudio n'a pas de serveur. Pour publier, chaque plateforme demande donc une **application développeur** à ton nom. C'est gratuit et à faire une seule fois.

Chaque réseau a sa page dans MyIAStudio (**YouTube**, **TikTok**, **Instagram**), qui te guide pas à pas : 1. les clés API, 2. le compte, 3. les publications. Le résumé ci-dessous en reprend les étapes.

### YouTube (Google Cloud)
1. Crée un projet sur https://console.cloud.google.com/projectcreate.
2. Active l'**API YouTube Data v3**.
3. Configure l'**écran de consentement OAuth** :
   - type **Externe** ;
   - ajoute ton adresse Gmail, et celles de tes amis, dans les **utilisateurs test**.
4. Va dans **Identifiants → Créer un ID client OAuth** et choisis le type **Application de bureau**. Aucune URL de redirection n'est à saisir.
5. Colle l'**ID client** et le **code secret** sur la page **YouTube** de MyIAStudio, puis clique sur **Connecter mon compte YouTube**.

À savoir :
- Tant que le projet est « en test », la connexion expire au bout de **7 jours**. Il suffit de cliquer sur « Reconnecter ».
- YouTube passe en **privé** les vidéos envoyées par un projet non audité. Pour publier en public automatiquement, demande l'audit gratuit « YouTube API Services ». Sinon, repasse la vidéo en public dans YouTube Studio.
- Le quota gratuit de l'API limite le nombre d'envois par jour, à quelques vidéos.

### TikTok
1. Crée une application sur https://developers.tiktok.com/apps (plateforme **Desktop**).
2. Ajoute les produits :
   - **Login Kit** ;
   - **Content Posting API**, en activant **Direct Post** ;
   - avec les autorisations `user.info.basic`, `video.upload` et `video.publish`.
3. Dans Login Kit, enregistre exactement cette adresse de redirection, sans oublier le `/` final :

   ```text
   http://127.0.0.1:3455/callback/
   ```

4. Ajoute ton compte TikTok, et ceux de tes amis, comme utilisateurs cibles du **Sandbox**, ou soumets l'application à la validation.
5. Colle la **Client key** et le **Client secret** sur la page **TikTok** de MyIAStudio, puis connecte ton compte.

Tant que TikTok n'a pas audité l'application, les vidéos publiées directement ne sont **visibles que par toi**. MyIAStudio bascule alors automatiquement en « Moi uniquement » et te prévient.

Autre option : le mode **Brouillon**. La vidéo arrive dans ta boîte TikTok et tu la publies à la main depuis l'application TikTok.

### Instagram (Meta)
1. Ton compte Instagram doit être **professionnel** (Créateur ou Entreprise) et **relié à une Page Facebook**.
2. Crée une app de type **Entreprise** sur https://developers.facebook.com/apps/creation/ et ajoute le produit **Facebook Login**.
3. Dans **Facebook Login → Paramètres**, ajoute cette URI de redirection OAuth valide :

   ```text
   https://www.facebook.com/connect/login_success.html
   ```

4. En mode développement, ajoute-toi, et tes amis, dans **Rôles de l'app → Testeurs**. Chaque testeur doit accepter l'invitation.
5. Colle l'**ID de l'app** et la **clé secrète** (Paramètres → Général) sur la page **Instagram** de MyIAStudio.
6. Clique sur **Connecter via Facebook** et coche la Page reliée à ton compte Instagram.

Autre option : **Avec un jeton**. Colle un jeton d'accès Instagram généré dans le tableau de bord Meta. Il est renouvelé automatiquement.

### Programmation des publications

| Plateforme | Ce qu'il faut à l'heure prévue |
|---|---|
| YouTube | Rien. La vidéo est envoyée tout de suite et YouTube la met en ligne à l'heure choisie, même si ton ordinateur est éteint (option « Programmation par YouTube », active par défaut). |
| TikTok, Instagram | MyIAStudio doit être **ouvert ou réduit dans la zone de notification**. Fermer la fenêtre réduit l'application sans la quitter. Si l'ordinateur était éteint, les publications en retard partent au démarrage suivant. Astuce : active **Paramètres → Plus de réglages → Lancer au démarrage de l'ordinateur**. |

---

## Partager avec tes amis

1. **Invite-les** sur ce dépôt privé (Settings → Collaborators). Ils téléchargent les installateurs depuis **Releases**.
2. **Clés API et ElevenLabs** : chacun saisit les siennes dans son application.
3. **Publication**, deux possibilités :
   - chacun crée ses propres applications développeur ;
   - ou tu les ajoutes comme **utilisateurs test / testeurs** dans tes applications Google, TikTok et Meta, et tu leur donnes les identifiants et secrets. Ne fais cela qu'avec des personnes de confiance.

---

## Développement

### Technologies
- **Application** : [Tauri 2](https://v2.tauri.app/) avec un cœur en **Rust**. Il gère la génération, les API, le montage FFmpeg, la publication et le planificateur.
- **Interface** : **React 19 + TypeScript + Tailwind CSS 4** (Vite). Le style « Liquid Glass » est défini dans `src/index.css` : fond aurore, matériaux en verre, boutons et champs. Il respecte les options système « Réduire les animations » et « Réduire la transparence ».
- **Données** : **SQLite** locale. Les secrets sont chiffrés en AES-256-GCM.
- **Taille** : l'installateur pèse environ 10 Mo, plus FFmpeg. Il utilise le moteur web du système (WebView2 sous Windows, WebKit sous macOS).

### Prérequis
- [Node.js](https://nodejs.org/) 22 ou plus récent.
- [Rust](https://rustup.rs/), version stable.
- Les [prérequis Tauri](https://v2.tauri.app/start/prerequisites/) de ton système : Visual Studio Build Tools et WebView2 sous Windows, Xcode Command Line Tools sous macOS, webkit2gtk sous Linux.

### Commandes

Installer les dépendances :

```bash
npm install
```

Lancer l'application en mode développement :

```bash
npm run app:dev
```

Aperçu de l'interface seule dans un navigateur, avec des données de démonstration :

```bash
npm run dev
```

Tests du moteur Rust :

```bash
cd src-tauri && cargo test
```

Construire l'installateur pour ton système :

```bash
npm run app:build
```

Pour embarquer FFmpeg dans un build local, il faut deux choses :
- placer le binaire dans `src-tauri/binaries/ffmpeg-<cible>`, par exemple `ffmpeg-x86_64-pc-windows-msvc.exe` ;
- ajouter `-- --config src-tauri/tauri.ffmpeg.conf.json` à la commande de build.

Sans ces deux étapes, l'application propose de télécharger FFmpeg au premier lancement.

### Organisation du code

```text
src/                     Interface React
  pages/                 Studio (chat + aperçu), Dashboard, pages YouTube / TikTok / Instagram, Paramètres,
                         onglet VoiceStudio (voicestudio/)
  components/            Composants (UI, fenêtre de publication...)
  lib/                   Appels au moteur (api.ts), types, formats, données de démo (mock.ts)
src-tauri/src/
  commands/              Commandes appelées par l'interface
  pipeline/              Chat du Studio (plan, description, hashtags) → voix → visuels → sous-titres → montage
  providers/             Claude, GPT, Gemini, ElevenLabs (multi-comptes), voix OpenAI, VoiceStudio (local, installation
                         et démarrage automatique dans voicestudio/app.rs), fal.ai, Pexels, visuels
  media/                 FFmpeg (détection, téléchargement, Ken Burns) et sous-titres ASS
  social/                OAuth, YouTube, TikTok, Instagram, planificateur des publications
  db.rs, models.rs       Base SQLite
  vault.rs               Coffre-fort chiffré des clés
  prompts.rs             Prompts par défaut (modifiables dans l'application)
.github/workflows/       CI (vérifications) et Release (installateurs Windows, macOS, Linux)
```

---

## Publier une nouvelle version

1. Change le numéro de version dans `package.json`, `src-tauri/tauri.conf.json` et `src-tauri/Cargo.toml`, puis pousse sur GitHub.
2. Va dans l'onglet **Actions → Release → Run workflow**. Tu peux aussi pousser un tag `vX.Y.Z`.
3. Au bout d'environ 20 minutes, la release `vX.Y.Z` apparaît avec les installateurs Windows, macOS (Apple Silicon et Intel) et Linux.

Sur un dépôt privé, les minutes GitHub Actions sont limitées par mois, et les minutes macOS comptent 10 fois. Lance donc une release seulement quand c'est utile.

---

## Confidentialité

- **Où sont les données** : tout reste sur ton ordinateur, dans le dossier de données de l'application et le dossier des vidéos :
  - Windows : `%APPDATA%\com.myiastudio.app`
  - macOS : `~/Library/Application Support/com.myiastudio.app`
  - Linux : `~/.local/share/com.myiastudio.app`
- **Clés et jetons** : ils sont chiffrés (AES-256-GCM).
  - Sous Windows, la clé de chiffrement est rangée dans le Gestionnaire d'identification.
  - Ailleurs, elle est dans un fichier protégé du dossier de données.
- **Offre gratuite de Gemini** : Google peut utiliser tes demandes et ses réponses pour améliorer ses produits, et des personnes peuvent les relire. N'y mets rien de confidentiel.
- **Réseau** : aucune télémétrie. Les requêtes partent directement vers les services que tu as configurés : fournisseurs d'IA, ElevenLabs, Pexels, YouTube, TikTok, Meta. Les échanges avec VoiceStudio restent sur ton ordinateur (adresse locale), sauf si tu indiques l'adresse d'un autre ordinateur. L'installation de VoiceStudio télécharge ses fichiers officiels sur GitHub (`api.github.com`, `github.com`).

---

## Dépannage

| Problème | Solution |
|---|---|
| « FFmpeg introuvable » | Paramètres → Plus de réglages → FFmpeg → **Télécharger**. |
| Google : « Accès bloqué » ou « application non validée » | Ajoute ton adresse dans les utilisateurs test du projet. Sur l'écran « Google n'a pas validé cette application », clique sur **Continuer**. |
| YouTube : la vidéo reste privée | Projet non audité : voir [YouTube](#youtube-google-cloud). |
| YouTube : quota dépassé | Le quota se recharge chaque jour (minuit, heure du Pacifique) : clique sur **Réessayer** le lendemain. |
| TikTok : erreur `redirect_uri` | L'adresse enregistrée doit être exactement `http://127.0.0.1:3455/callback/`. |
| TikTok : vidéo visible par toi seul | Application non auditée : voir [TikTok](#tiktok). |
| Instagram : « aucun compte professionnel trouvé » | Passe le compte en professionnel, relie-le à une Page Facebook et coche cette Page pendant la connexion. |
| ElevenLabs : « unusual activity » | Offre gratuite bloquée par ElevenLabs : utilise un compte payant. |
| VoiceStudio : « n'est pas lancé » | Clique sur **Démarrer VoiceStudio**, ou active « Démarrer VoiceStudio tout seul » dans Paramètres → Voix → Plus de réglages. S'il ne démarre toujours pas, clique sur **Ouvrir VoiceStudio** : sa fenêtre montre ce qui bloque. S'il tourne sur un autre ordinateur, indique son adresse dans Plus de réglages. |
| VoiceStudio : « Termine la configuration » | Clique sur **Ouvrir VoiceStudio** et termine sa configuration dans sa fenêtre (une seule fois). |
| VoiceStudio : installation impossible | Vérifie ta connexion à Internet, puis clique sur **Réessayer l'installation**. Si GitHub refuse (trop de demandes), réessaie un peu plus tard, ou installe-le depuis https://voicestudio.sh/fr/ : MyIAStudio le trouve tout seul. |
| VoiceStudio sur un Mac Intel | VoiceStudio demande une puce Apple pour fabriquer les voix. Utilise ElevenLabs ou OpenAI, ou un VoiceStudio lancé sur un autre ordinateur (son adresse dans Plus de réglages). |
| VoiceStudio : sous-titres impossibles | Installe un modèle de transcription dans la bibliothèque de modèles de VoiceStudio, ou choisis « Synchronisés sur la voix ». |
| VoiceStudio : effets sonores indisponibles | Ils demandent une carte graphique NVIDIA. Installe le modèle d'effets sonores dans VoiceStudio, puis clique sur **Revérifier**. |
| VoiceStudio : « Garder la façon de parler » refusé | Installe le moteur CosyVoice dans VoiceStudio. Sans lui, décoche l'option (impossible pour une vidéo). |
| VoiceStudio : doublage arrêté à la traduction | Avec « IA de MyIAStudio », vérifie la clé API de l'IA du script dans Paramètres, ou choisis la traduction « VoiceStudio ». |
| Publication TikTok / Instagram en retard | L'application était fermée : elle publie au démarrage suivant. Active le lancement au démarrage. |

**Journaux** (à joindre si tu signales un bug) :
- Windows : `%LOCALAPPDATA%\com.myiastudio.app\logs`
- macOS : `~/Library/Logs/com.myiastudio.app`
- Linux : `~/.local/share/com.myiastudio.app/logs`

---

### Licences des composants inclus
- **Polices** : Poppins et Anton (SIL Open Font License).
- **FFmpeg** : binaires statiques du projet [ffmpeg-static](https://github.com/eugeneware/ffmpeg-static), sous licence GPL/LGPL de leurs auteurs.
