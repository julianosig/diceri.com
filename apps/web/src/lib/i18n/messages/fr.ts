import type { Messages } from './en.ts';

export const fr: Messages = {
	meta: { title: 'Diceri — alternative à Google Meet avec traduction vocale bidirectionnelle' },
	header: {
		signOut: 'Se déconnecter',
		deleteVoice: 'Supprimer ma voix',
		deleteVoiceConfirm:
			'Supprimer l’enregistrement de votre voix ? Vous en enregistrerez un nouveau lors de votre prochain appel.',
		voiceDeleted: 'L’enregistrement de votre voix a été supprimé.',
		voiceDeleteFailed:
			'Impossible de supprimer votre voix pour le moment. Rien n’a été supprimé ; réessayez.',
		language: 'Langue',
		toDark: 'Passer au thème sombre',
		toLight: 'Passer au thème clair'
	},
	hero: {
		headline: 'L’alternative à Google Meet',
		promise: 'où vous parlez et écoutez dans votre propre langue.',
		voice: 'Chacun dans la réunion entend votre voix dans sa langue.',
		openSource: 'Nous sommes open source',
		illustration:
			'Illustration : une personne parle, Diceri traduit au milieu et l’autre personne l’entend dans sa propre langue.'
	},
	onboarding: {
		label: 'Nom d’utilisateur de la salle',
		mascotTitle: 'Choisissez la mascotte de votre salle',
		mascotHint: 'Elle accueille chaque visiteur',
		continue: 'Continuer',
		back: 'Retour',
		usernamePlaceholder: 'nom_de_salle',
		checking: (handle: string) => `Vérification de @${handle}…`,
		available: (handle: string) => `@${handle} est libre — réservez-le`,
		welcomeBack: (handle: string) => `Bon retour, @${handle}`,
		invalid: '3 à 20 lettres (a–z), chiffres ou _, en commençant par une lettre.',
		checkFailed: 'Impossible de vérifier le nom. Réessayez.',
		password: 'Mot de passe',
		repeatPassword: 'Répétez le mot de passe',
		newPasswordPlaceholder: (min: number) => `Au moins ${String(min)} caractères`,
		passwordPlaceholder: 'Votre mot de passe',
		repeatPlaceholder: 'Saisissez-le à nouveau',
		passwordsMatch: 'Les mots de passe correspondent',
		tooShort: (min: number) => `Utilisez au moins ${String(min)} caractères.`,
		tooLong: (max: number) => `Utilisez au plus ${String(max)} caractères.`,
		tooEasy:
			'Trop facile à deviner. Essayez quelques mots sans rapport, comme loutre-bleue-chante.',
		mismatch: 'Les mots de passe ne correspondent pas.',
		create: 'Créer ma salle',
		creating: 'Création…',
		signIn: 'Se connecter',
		signingIn: 'Connexion…',
		taken: 'Ce nom vient d’être pris.',
		wrongPassword: 'Mot de passe incorrect.',
		failed: 'Une erreur est survenue. Réessayez.'
	},
	mascots: {
		legend: 'Mascotte de la salle',
		names: {
			wizard: 'Sorcier',
			robot: 'Robot',
			astronaut: 'Astronaute',
			alien: 'Extraterrestre',
			ninja: 'Ninja',
			dragon: 'Dragon',
			knight: 'Chevalier',
			ghost: 'Fantôme',
			cybercat: 'Chat cyber',
			slime: 'Slime',
			pirate: 'Pirate de l’espace',
			gamer: 'Gamer'
		}
	},
	openRoom: {
		whoGetsIn: 'Qui peut entrer',
		approval: 'J’approuve chaque personne',
		open: 'Tout le monde peut entrer',
		openHint: 'Quiconque connaît votre @ entre directement tant que la salle est ouverte.',
		submit: 'Ouvrir ma salle',
		submitting: 'Ouverture…',
		failed: 'Impossible d’ouvrir votre salle. Réessayez.'
	},
	roomOffline: {
		liveTitle: (h: string) => `@${h} n’est pas en direct pour le moment`,
		liveBody: (h: string) =>
			`Cette salle s’ouvre quand @${h} lance un appel. Revenez bientôt — ou ouvrez votre propre salle en quelques secondes.`,
		createOwn: 'Créer ma propre salle',
		tryAgain: 'Réessayer',
		freeTitle: (h: string) => `@${h} est encore libre !`,
		freeBody: 'Personne n’a encore réservé cette salle. Elle peut être à vous.',
		claim: (h: string) => `Réserver @${h}`,
		home: 'Retour à l’accueil'
	},
	lobby: {
		joinRoomTitle: (handle: string) => `Rejoindre @${handle}`,
		joinRoomHint:
			'Pour rejoindre cet appel, connectez-vous avec votre nom d’utilisateur Diceri, ou créez-en un gratuitement si vous êtes nouveau. Cela prend une minute et permet à chacun de vous entendre dans sa langue, avec votre propre voix.',
		camera: 'Caméra',
		cameraOn: 'Activer la caméra',
		cameraOff: 'Couper la caméra',
		cameraBlocked: 'Autorisez la caméra dans votre navigateur pour afficher votre vidéo.',
		cameraUnavailable: 'Aucune caméra trouvée.',
		joinTitle: 'Rejoindre la réunion',
		yourName: 'Votre nom',
		hearEveryoneIn: 'Entendre tout le monde en',
		microphone: 'Micro',
		systemDefault: 'Valeur par défaut du système',
		microphonePreview: 'Aperçu du micro',
		joinNow: 'Participer',
		askToJoin: 'Demander à participer',
		alreadyInCall:
			'Vous êtes déjà dans cet appel dans un autre onglet. Si vous entrez ici, l’appel passe dans cet onglet.',
		joining: 'Connexion…',
		micBlocked:
			'L’accès au micro a été bloqué. Autorisez-le dans la barre d’adresse du navigateur.',
		micUnavailable: 'Impossible d’accéder au micro.',
		waitingToJoin: 'En attente pour rejoindre',
		deny: 'Refuser',
		admit: 'Accepter',
		wantsToJoin: (name: string) => `${name} souhaite rejoindre cet appel`,
		hears: (language: string) => `(entend en ${language})`,
		dismiss: 'Ignorer',
		cantJoin: 'Vous ne pouvez pas rejoindre cette réunion',
		declined: 'L’organisateur a refusé votre demande.',
		somethingWrong: 'Une erreur est survenue',
		back: 'Retour',
		asking: 'Demande d’accès en cours…',
		willJoin: 'Vous rejoindrez la réunion dès que quelqu’un vous aura accepté.',
		cancel: 'Annuler'
	},
	voice: {
		requiredHint: (seconds: number) =>
			`Lisez une courte phrase pendant ${String(seconds)} secondes : tout le monde entend vos traductions avec votre propre voix. Conservé, chiffré, avec votre compte.`,
		pro: 'Pro',
		paidSoon: 'Bientôt disponible en option payante.',
		section: 'Votre voix',
		recording: 'Enregistrement · lisez à voix haute',
		secondsLeft: (seconds: number) => `${String(seconds)} s`,
		done: 'Terminé',
		keepReading: (seconds: number) => `Continuez à lire (${String(seconds)} s min.)`,
		creating: 'Création de votre voix…',
		ready: 'Votre voix est prête',
		redo: 'Recommencer',
		readyHint:
			'Les traductions auront votre voix. L’enregistrement est conservé, chiffré, avec votre compte.',
		keptReady: 'Votre voix enregistrée est prête',
		keptHint:
			'L’enregistrement conservé avec votre compte est utilisé. Supprimez-le à tout moment depuis votre menu @.',
		title: 'Donnez votre voix aux traductions',
		hint: (seconds: number) =>
			`Lisez une courte phrase pendant ${String(seconds)} secondes. Facultatif ; conservé, chiffré, avec votre compte.`,
		tryAgain: 'Réessayer',
		record: (seconds: number) => `Enregistrer ma voix (${String(seconds)} s)`,
		noVoice: 'Nous ne vous avons pas bien entendu. Lisez la phrase à voix haute et réessayez.',
		micNeeded: 'L’accès au micro est nécessaire pour enregistrer votre voix.',
		failed: 'Impossible de créer votre voix.'
	},
	call: {
		turnOnCamera: 'Activer la caméra',
		turnOffCamera: 'Couper la caméra',
		turnOnMic: 'Activer le micro',
		turnOffMic: 'Désactiver le micro',
		leaveCall: 'Quitter l’appel',
		justLeave: 'Quitter simplement l’appel',
		endForEveryone: 'Mettre fin à l’appel pour tous',
		people: 'Participants',
		audioSettings: 'Paramètres audio',
		guest: 'Invité',
		enableAudio: 'Cliquez pour activer l’audio des autres participants',
		connecting: 'Connexion…',
		inCall: 'En appel',
		closePanel: 'Fermer le panneau',
		you: (name: string) => `${name} (Vous)`,
		micOff: 'Micro désactivé',
		hearsEveryoneIn: 'Entend tout le monde en',
		hears: (language: string) => `entend en ${language}`,
		meetingDetails: 'Détails de la réunion',
		meetingReady: 'Votre réunion est prête',
		close: 'Fermer',
		shareLink:
			'Partagez ce lien avec la personne à qui vous voulez parler. Vous devrez l’accepter pour qu’elle entre.',
		copyLink: 'Copier le lien de la réunion',
		linkCopied: 'Lien copié',
		captions: 'Sous-titres',
		filterUnsupported: 'Le filtre anti-bruit avancé n’est pas pris en charge par ce navigateur.',
		filterFailed: 'Le filtre anti-bruit avancé a échoué.',
		micUnpublished: 'Impossible de diffuser le micro.',
		micChangeFailed: 'Ce micro n’a pas pu être utilisé ; vous restez sur le précédent.',
		micLost: 'Votre micro ne fonctionne plus. Choisissez-en un dans les réglages audio.',
		monitorFailed: 'Impossible de vous entendre via le serveur. Réessayez dans un instant.',
		record: 'Enregistrer l’appel',
		stopRecording: 'Arrêter l’enregistrement et sauvegarder la vidéo',
		recordNoTabSound:
			'L’enregistrement a besoin du son de l’onglet : partagez cet onglet avec son audio et réessayez.',
		recordFailed: 'Ce navigateur n’a pas pu enregistrer l’appel.'
	},
	audio: {
		microphone: 'Micro',
		systemDefault: 'Valeur par défaut du système',
		noiseAndEcho: 'Bruit et écho',
		aiFilter: 'Filtre anti-bruit IA (Krisp)',
		filterOff: 'Désactivé',
		filterNoise: 'Bruit',
		filterVoice: 'Ma voix uniquement',
		filterOffHint: 'Traitement du navigateur uniquement.',
		filterNoiseHint: 'Supprime le bruit de fond, garde toutes les voix.',
		filterVoiceHint: 'Supprime aussi les autres personnes qui parlent à côté (facturé à part).',
		suppression: 'Réduction du bruit du navigateur',
		suppressionOff: 'Désactivée tant que le filtre IA est actif.',
		suppressionHint: 'Filtre de base intégré.',
		autoGain: 'Gain automatique',
		autoGainHint: 'Garde votre volume stable.',
		outgoingLevel: 'Niveau sortant (après filtrage)',
		muted: 'Coupé',
		hearMyself: 'M’entendre',
		headphones: 'Utilisez un casque, sinon la salle vous entendra deux fois.',
		monitorOff: 'Désactivé',
		local: 'Local',
		viaServer: 'Via le serveur',
		monitorOffHint: 'Vous ne vous entendez pas.',
		localHint:
			'Écoutez votre micro après le filtre anti-bruit, instantanément. Pour juger le filtre.',
		viaServerHint:
			'Écoutez-vous après un aller-retour par le serveur média. Pour juger la transmission.',
		connection: 'Connexion',
		direction: 'Sens',
		bitrate: 'Débit',
		loss: 'Perte',
		jitter: 'Gigue',
		rtt: 'RTT',
		sending: 'Envoi',
		receiving: 'Réception'
	},
	meeting: {
		left: 'Vous avez quitté la réunion',
		disconnected: 'Vous avez été déconnecté',
		movedElsewhere: 'Cet appel continue dans un autre onglet ou appareil',
		endedByMe: 'Vous avez mis fin à l’appel pour tous',
		endedByHost: 'L’organisateur a mis fin à l’appel',
		rejoin: 'Revenir',
		home: 'Revenir à l’écran d’accueil',
		guestOfferTitle: 'Vous avez aimé parler avec votre propre voix ?',
		guestOfferText:
			'Créez un compte gratuit pour garder la voix que vous venez d’enregistrer et avoir votre propre salle.',
		guestSignUp: 'Créer mon compte',
		guestNoThanks: 'Non merci, supprimer ma voix',
		guestDeclineFailed:
			'Votre voix n’a pas pu être supprimée pour l’instant. Réessayez dans un instant.'
	},
	transcript: {
		title: 'Transcription',
		copy: 'Copier',
		download: 'Télécharger',
		empty: 'Rien n’a été dit pendant votre présence dans l’appel.',
		copied: 'Transcription copiée'
	},
	plans: {
		betaLeft: 'places restantes',
		betaDetail: (total: number) => `Bêta publique · ${String(total)} au total`,
		betaFull: 'Toutes les places sont prises pour le moment',
		usedThisMonth: (used: number, total: number) =>
			`${String(used)} sur ${String(total)} min utilisées ce mois-ci`,
		freeLine: (minutes: number) => `Gratuit : ${String(minutes)} min d’appels chaque mois.`
	},
	limits: {
		full: 'Cet appel est complet : il accueille deux personnes. Réessayez quand quelqu’un partira.',
		beta: 'Diceri est en bêta publique et toutes les places sont prises pour le moment. Réessayez plus tard.',
		network:
			'Ce réseau a déjà réservé le nombre maximal de noms de salle. Connectez-vous plutôt avec l’un d’eux.',
		quota:
			'Vous avez utilisé les minutes d’appel de votre offre ce mois-ci. Elles se renouvellent le 1er (UTC).',
		daily:
			'Vous avez utilisé vos minutes d’appel gratuites du jour. Elles se renouvellent à minuit (UTC).',
		monthly:
			'La capacité gratuite de Diceri pour ce mois est épuisée. Elle se renouvelle le 1er (UTC).',
		busy: 'Diceri est à pleine capacité pour le moment. Réessayez dans quelques minutes.',
		timeLeft: (time: string) => `${time} restantes`,
		timeUp: 'Votre temps d’appel gratuit est écoulé',
		timeUpHint:
			'Vous avez utilisé les minutes gratuites de ce mois. Elles se renouvellent le 1er (UTC).'
	},
	terms: {
		title: 'Conditions d’utilisation',
		updated: 'Dernière mise à jour : 27 novembre 2026',
		notice:
			'En créant votre salle, vous acceptez les conditions d’utilisation, y compris la conservation de l’enregistrement de votre voix, chiffré, pour recréer votre voix pendant les appels.',
		read: 'Lire les conditions d’utilisation',
		sections: [
			{
				heading: 'Ce qu’est Diceri',
				body: 'Diceri est un service d’appels vidéo avec traduction vocale en direct, exploité comme logiciel libre et open source (AGPL-3.0). Chaque compte possède une salle à l’adresse diceri.com/@username. Utiliser Diceri signifie accepter ces conditions.'
			},
			{
				heading: 'Votre compte',
				body: 'Vous vous inscrivez avec un nom d’utilisateur et un mot de passe ; aucune adresse e-mail n’est demandée. Gardez votre mot de passe pour vous. Seuls quelques comptes peuvent être créés par réseau, et l’offre gratuite inclut un nombre mensuel de minutes d’appel.'
			},
			{
				heading: 'Votre voix',
				body: 'Pour rejoindre un appel, vous enregistrez environ 10 secondes de votre voix. Nous l’utilisons pour créer une copie de votre voix chez notre fournisseur de voix, afin que les autres entendent vos traductions avec votre propre voix. Nous conservons l’enregistrement avec votre compte, chiffré, afin de pouvoir recréer votre voix lors d’appels ultérieurs, y compris avec un autre fournisseur de voix si nous en changeons. Il sert uniquement à prononcer vos propres traductions, jamais à parler à la place de quelqu’un d’autre, et il n’est jamais vendu ni partagé à d’autres fins.'
			},
			{
				heading: 'Supprimer votre voix',
				body: 'Vous pouvez supprimer votre enregistrement à tout moment avec « Supprimer ma voix » dans votre menu @ ; il est aussi supprimé avec votre compte. La copie de votre voix créée chez le fournisseur de voix est conservée pour vos appels tant que votre enregistrement existe, et elle est supprimée avec lui.'
			},
			{
				heading: 'Ce que nous conservons, et ce que nous ne conservons pas',
				body: 'Nous conservons votre nom d’utilisateur, une forme protégée de votre mot de passe, la mascotte de votre salle, votre offre, le nombre de minutes d’appel utilisées, une empreinte chiffrée du réseau depuis lequel vous vous êtes inscrit (jamais votre adresse IP) et l’enregistrement de votre voix. Nous n’enregistrons pas les appels et ne conservons pas ce qui a été dit : les transcriptions et les sous-titres restent dans votre navigateur.'
			},
			{
				heading: 'Prestataires',
				body: 'Les appels passent par LiveKit ; la parole est transcrite, traduite et prononcée par ElevenLabs, Inworld, Soniox et Google Gemini. Ils ne reçoivent que ce qui est nécessaire pour assurer l’appel.'
			},
			{
				heading: 'Usage loyal',
				body: 'N’utilisez pas Diceri pour enfreindre la loi, harceler des personnes ou usurper l’identité de quelqu’un. Nous pouvons limiter ou fermer les comptes qui abusent du service. Diceri est fourni tel quel, sans garantie.'
			},
			{
				heading: 'Modifications',
				body: 'Nous pouvons mettre à jour ces conditions ; la date ci-dessus indique la dernière version. Questions : ouvrez une issue sur github.com/julianosig/diceri.com.'
			}
		]
	},
	footer: {
		freeSoftware: 'Logiciel libre',
		sourceCode: 'Code source',
		terms: 'Conditions d’utilisation'
	}
};
