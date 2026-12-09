package com.aaa.solo.mobile

import android.Manifest
import android.app.KeyguardManager
import android.content.Context
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.os.CancellationSignal
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.security.keystore.UserNotAuthenticatedException
import android.util.Base64
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.PrivateKey
import java.security.spec.MGF1ParameterSpec
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.OAEPParameterSpec
import javax.crypto.spec.PSource
import javax.crypto.spec.SecretKeySpec
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.media.AudioManager
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

class MainActivity : TauriActivity() {
  private var vueWeb: WebView? = null
  private val voix = Voix()
  private val coffre = Coffre()

  // Android 7 à 9 : le code de l'appareil, par l'écran de verrouillage.
  private val demandeCode = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
    coffre.apresAuthentification(r.resultCode == RESULT_OK)
  }

  // Enregistré à la construction de l'activité : Android l'exige avant onStart.
  private val demandeMicro = registerForActivityResult(ActivityResultContracts.RequestPermission()) { accorde ->
    voix.apresAutorisation(accorde)
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    vueWeb = webView
    webView.addJavascriptInterface(Installateur(), "SoloAndroid")
    webView.addJavascriptInterface(voix, "SoloVoix")
    webView.addJavascriptInterface(coffre, "SoloCoffre")
  }

  // Le micro ne reste jamais ouvert derrière une autre app.
  override fun onPause() {
    voix.couper("arriere-plan")
    super.onPause()
  }

  override fun onDestroy() {
    voix.liberer()
    super.onDestroy()
  }

  /**
   * Installe la mise à jour **depuis l'app**, sans passer par le navigateur :
   * l'APK a été téléchargé par l'app elle-même (`telecharger_mise_a_jour`,
   * côté Rust) dans son cache, et c'est l'installateur d'Android qui prend la
   * suite — il demande toujours l'accord de la personne.
   *
   * SECURITY: aucun paramètre. Le seul fichier qu'on puisse faire installer est
   * `cache/maj/solo.apk`, dans le dossier privé de l'app, où seul le
   * téléchargement depuis l'agent jumelé écrit. Android refuse en plus une mise
   * à jour qui n'est pas signée par la même clé que l'app installée.
   */
  inner class Installateur {
    @JavascriptInterface
    fun installer(): String {
      val apk = File(cacheDir, "maj/solo.apk")
      if (!apk.isFile) return "absent"
      // Android 8 et plus : installer une app demande une autorisation propre
      // à l'app qui installe. Sans elle, on ouvre le réglage, et la personne
      // réappuie une fois autorisée.
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && !packageManager.canRequestPackageInstalls()) {
        startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:$packageName")))
        return "autorisation"
      }
      val uri = FileProvider.getUriForFile(this@MainActivity, "$packageName.fileprovider", apk)
      startActivity(
        Intent(Intent.ACTION_VIEW).apply {
          setDataAndType(uri, "application/vnd.android.package-archive")
          addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
      )
      return "ok"
    }
  }

  /**
   * La reconnaissance vocale **d'Android** (`SpeechRecognizer`), pour dicter
   * une note. Solo n'embarque aucun modèle : il règle la reconnaissance
   * (français, sur l'appareil d'abord, cinq propositions, vocabulaire de la
   * note) et c'est l'interface qui choisit, parmi les propositions, celle qui
   * a un sens dans le document (`editeur/voix.ts`).
   *
   * L'écoute est continue : Android s'arrête à chaque silence, elle repart
   * d'elle-même tant qu'on ne l'a pas arrêtée. Chaque événement part vers la
   * page en `CustomEvent("solo-voix")`.
   *
   * SECURITY: seule la page de l'app (`tauri.localhost`) peut ouvrir le micro ;
   * Android affiche son témoin d'enregistrement, et l'écoute se coupe dès que
   * l'app passe en arrière-plan. Rien n'est enregistré : seul le texte reconnu
   * arrive à la page.
   */
  inner class Voix {
    private val principal = Handler(Looper.getMainLooper())
    private var reconnaissance: SpeechRecognizer? = null
    private var active = false
    private var surAppareil = true
    /** Reprises ratées d'affilée : au-delà, on s'arrête au lieu de tourner. */
    private var rates = 0
    private var vocabulaire = ArrayList<String>()

    @JavascriptInterface
    fun disponible(): Boolean = SpeechRecognizer.isRecognitionAvailable(this@MainActivity)

    /** `"ok"`, `"autorisation"` (Android demande le micro, l'écoute part si
     *  la personne accepte), `"indisponible"` ou `"refuse"`. */
    @JavascriptInterface
    fun demarrer(vocabulaireJson: String): String {
      if (!disponible()) return "indisponible"
      val liste = ArrayList<String>()
      try {
        val tableau = JSONArray(vocabulaireJson)
        for (i in 0 until minOf(tableau.length(), 100)) liste.add(tableau.getString(i))
      } catch (_: Exception) {
        // Vocabulaire illisible : on écoute quand même, sans biais.
      }
      principal.post {
        if (!depuisLApp()) return@post
        vocabulaire = liste
        active = true
        surAppareil = true
        rates = 0
        if (ContextCompat.checkSelfPermission(this@MainActivity, Manifest.permission.RECORD_AUDIO)
          == PackageManager.PERMISSION_GRANTED
        ) {
          ecouter()
        } else {
          demandeMicro.launch(Manifest.permission.RECORD_AUDIO)
        }
      }
      return if (ContextCompat.checkSelfPermission(this@MainActivity, Manifest.permission.RECORD_AUDIO)
        == PackageManager.PERMISSION_GRANTED
      ) "ok" else "autorisation"
    }

    @JavascriptInterface
    fun arreter() {
      principal.post { couper("demande") }
    }

    fun apresAutorisation(accorde: Boolean) {
      if (!active) return
      if (accorde) ecouter() else {
        active = false
        rendreSons()
        envoyer(JSONObject().put("type", "erreur").put("raison", "micro-refuse"))
      }
    }

    fun couper(raison: String) {
      if (!active) return
      active = false
      rendreSons()
      reconnaissance?.cancel()
      envoyer(JSONObject().put("type", "arret").put("raison", raison))
    }

    fun liberer() {
      active = false
      rendreSons()
      reconnaissance?.destroy()
      reconnaissance = null
    }

    private fun depuisLApp(): Boolean = Uri.parse(vueWeb?.url ?: "").host == "tauri.localhost"

    private fun intention(): Intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
      putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
      putExtra(RecognizerIntent.EXTRA_LANGUAGE, "fr-FR")
      putExtra(RecognizerIntent.EXTRA_LANGUAGE_PREFERENCE, "fr-FR")
      putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 5)
      putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
      putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, surAppareil)
      // Une pause pour réfléchir ne coupe pas la phrase (indicatif : certains
      // moteurs l'ignorent).
      putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_COMPLETE_SILENCE_LENGTH_MILLIS, 1800L)
      putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_POSSIBLY_COMPLETE_SILENCE_LENGTH_MILLIS, 1500L)
      if (Build.VERSION.SDK_INT >= 33 && vocabulaire.isNotEmpty()) {
        putStringArrayListExtra(RecognizerIntent.EXTRA_BIASING_STRINGS, vocabulaire)
      }
    }

    /**
     * Le bip d'Android à chaque reprise de l'écoute (après chaque silence) :
     * aucune option ne le retire, il passe selon les versions par le son des
     * médias, des notifications ou du système. On coupe ces trois-là le temps
     * de l'écoute, et on rend exactement ce qu'on a coupé — un son déjà muet
     * le reste. La sonnerie des appels n'est jamais touchée.
     */
    private val sonsBip = intArrayOf(AudioManager.STREAM_MUSIC, AudioManager.STREAM_NOTIFICATION, AudioManager.STREAM_SYSTEM)
    private val coupes = mutableListOf<Int>()

    private fun couperSons() {
      if (coupes.isNotEmpty()) return
      val audio = getSystemService(AUDIO_SERVICE) as AudioManager
      for (flux in sonsBip) {
        try {
          if (!audio.isStreamMute(flux)) {
            audio.adjustStreamVolume(flux, AudioManager.ADJUST_MUTE, 0)
            coupes.add(flux)
          }
        } catch (_: SecurityException) {
          // « Ne pas déranger » interdit de toucher ce son : le bip restera.
        }
      }
    }

    private fun rendreSons() {
      if (coupes.isEmpty()) return
      val audio = getSystemService(AUDIO_SERVICE) as AudioManager
      for (flux in coupes) {
        try {
          audio.adjustStreamVolume(flux, AudioManager.ADJUST_UNMUTE, 0)
        } catch (_: SecurityException) {
        }
      }
      coupes.clear()
    }

    private fun ecouter() {
      if (!active) return
      couperSons()
      val r = reconnaissance ?: SpeechRecognizer.createSpeechRecognizer(this@MainActivity).also {
        it.setRecognitionListener(Ecouteur())
        reconnaissance = it
      }
      r.startListening(intention())
    }

    /** Repart après un silence, tant que l'écoute est active. */
    private fun reprendre(delai: Long = 0) {
      if (!active) return
      principal.postDelayed({ ecouter() }, delai)
    }

    private fun envoyer(evenement: JSONObject) {
      principal.post {
        if (!depuisLApp()) return@post
        vueWeb?.evaluateJavascript(
          "window.dispatchEvent(new CustomEvent('solo-voix',{detail:$evenement}))",
          null
        )
      }
    }

    private inner class Ecouteur : RecognitionListener {
      override fun onReadyForSpeech(params: Bundle?) {
        envoyer(JSONObject().put("type", "pret"))
      }

      override fun onPartialResults(partialResults: Bundle?) {
        val texte = partialResults?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()
        if (!texte.isNullOrBlank()) {
          rates = 0
          envoyer(JSONObject().put("type", "partiel").put("texte", texte))
        }
      }

      override fun onResults(results: Bundle?) {
        val textes = results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION) ?: arrayListOf()
        val confiances = results?.getFloatArray(SpeechRecognizer.CONFIDENCE_SCORES)
        val hypotheses = JSONArray()
        textes.forEachIndexed { i, t ->
          hypotheses.put(JSONObject().put("texte", t).put("confiance", (confiances?.getOrNull(i) ?: -1f).toDouble()))
        }
        if (hypotheses.length() > 0) envoyer(JSONObject().put("type", "resultat").put("hypotheses", hypotheses))
        reprendre()
      }

      override fun onError(error: Int) {
        when (error) {
          // Un silence, rien de reconnu : on réécoute.
          SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT -> reprendre()
          SpeechRecognizer.ERROR_RECOGNIZER_BUSY, SpeechRecognizer.ERROR_CLIENT ->
            if (++rates > 5) erreur("bloquee") else reprendre(400)
          // Le français n'est pas installé sur l'appareil : on accepte le réseau.
          SpeechRecognizer.ERROR_LANGUAGE_UNAVAILABLE, SpeechRecognizer.ERROR_LANGUAGE_NOT_SUPPORTED ->
            if (surAppareil) {
              surAppareil = false
              reprendre()
            } else erreur("langue")
          SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> erreur("micro-refuse")
          SpeechRecognizer.ERROR_NETWORK, SpeechRecognizer.ERROR_NETWORK_TIMEOUT -> erreur("reseau")
          else -> erreur("code-$error")
        }
      }

      private fun erreur(raison: String) {
        active = false
        rendreSons()
        envoyer(JSONObject().put("type", "erreur").put("raison", raison))
      }

      override fun onBeginningOfSpeech() {}
      override fun onRmsChanged(rmsdB: Float) {}
      override fun onBufferReceived(buffer: ByteArray?) {}
      override fun onEndOfSpeech() {}
      override fun onEvent(eventType: Int, params: Bundle?) {}
    }
  }

  /**
   * Lire un secret du coffre, à la demande (décidé le 2026-12-05).
   *
   * L'app crée une paire RSA dans le Keystore d'Android ; la clé privée n'en
   * sort jamais et ne sert qu'après l'empreinte ou le code de l'appareil,
   * pour cinq minutes. L'agent scelle la valeur pour la clé publique
   * (`vault::lecture` : RSA-OAEP SHA-256 / MGF1-SHA-1, puis AES-256-GCM lié à
   * « projet:clé ») ; ici, on l'ouvre et on la rend à la page.
   *
   * SECURITY: seule la page de l'app (`tauri.localhost`) reçoit une valeur ;
   * rien n'est écrit sur le disque ; la clé privée est inutilisable sans
   * l'authentification de la personne, et ne quitte pas le Keystore.
   */
  inner class Coffre {
    private val alias = "solo-lecture"
    private val principal = Handler(Looper.getMainLooper())
    private var enAttente: (() -> Unit)? = null
    private var refus: ((String) -> Unit)? = null

    private fun magasin(): KeyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }

    private fun creer() {
      val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_DECRYPT)
        .setKeySize(2048)
        .setDigests(KeyProperties.DIGEST_SHA256, KeyProperties.DIGEST_SHA1)
        .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_RSA_OAEP)
        .setUserAuthenticationRequired(true)
        .apply {
          if (Build.VERSION.SDK_INT >= 30) {
            setUserAuthenticationParameters(
              300,
              KeyProperties.AUTH_BIOMETRIC_STRONG or KeyProperties.AUTH_DEVICE_CREDENTIAL
            )
          } else {
            @Suppress("DEPRECATION")
            setUserAuthenticationValidityDurationSeconds(300)
          }
        }
        .build()
      KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_RSA, "AndroidKeyStore").run {
        initialize(spec)
        generateKeyPair()
      }
    }

    /** La clé publique de lecture (SPKI, base64), créée au premier appel. */
    @JavascriptInterface
    fun cle(): String = try {
      val ks = magasin()
      if (!ks.containsAlias(alias)) creer()
      val publique = ks.getCertificate(alias).publicKey.encoded
      JSONObject().put("cle", Base64.encodeToString(publique, Base64.NO_WRAP)).toString()
    } catch (e: Throwable) {
      val verrou = (getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager).isDeviceSecure
      JSONObject().put(
        "erreur",
        if (!verrou) "Configure un verrouillage de l'écran (code, schéma ou empreinte) pour lire le coffre."
        else "Clé de lecture indisponible : ${e.javaClass.simpleName}"
      ).toString()
    }

    /** Ouvre une lecture ; la réponse arrive par l'événement `solo-coffre`. */
    @JavascriptInterface
    fun ouvrir(id: String, lectureJson: String, contexte: String): String {
      val depuisLApp = urlDeLApp()
      if (!depuisLApp) return JSONObject().put("erreur", "réservé à l'app").toString()
      Thread { tenter(id, lectureJson, contexte, true) }.start()
      return "{}"
    }

    private fun tenter(id: String, lectureJson: String, contexte: String, authentifier: Boolean) {
      try {
        val l = JSONObject(lectureJson)
        val prive = magasin().getKey(alias, null) as PrivateKey
        val rsa = Cipher.getInstance("RSA/ECB/OAEPWithSHA-256AndMGF1Padding")
        rsa.init(
          Cipher.DECRYPT_MODE,
          prive,
          OAEPParameterSpec("SHA-256", "MGF1", MGF1ParameterSpec.SHA1, PSource.PSpecified.DEFAULT)
        )
        val k = rsa.doFinal(Base64.decode(l.getString("cle"), Base64.DEFAULT))
        val aes = Cipher.getInstance("AES/GCM/NoPadding")
        aes.init(Cipher.DECRYPT_MODE, SecretKeySpec(k, "AES"), GCMParameterSpec(128, Base64.decode(l.getString("nonce"), Base64.DEFAULT)))
        aes.updateAAD(contexte.toByteArray(Charsets.UTF_8))
        val clair = String(aes.doFinal(Base64.decode(l.getString("chiffre"), Base64.DEFAULT)), Charsets.UTF_8)
        envoyer(JSONObject().put("id", id).put("valeur", clair))
      } catch (e: UserNotAuthenticatedException) {
        if (!authentifier) return envoyer(JSONObject().put("id", id).put("erreur", "authentification refusée"))
        principal.post {
          // Une erreur ici (permission, invite indisponible) ne doit jamais
          // fermer l'app : elle revient à la page comme un message.
          try {
            demander(
              { Thread { tenter(id, lectureJson, contexte, false) }.start() },
              { raison -> envoyer(JSONObject().put("id", id).put("erreur", raison)) }
            )
          } catch (t: Throwable) {
            envoyer(JSONObject().put("id", id).put("erreur", "authentification impossible : ${t.javaClass.simpleName}"))
          }
        }
      } catch (e: KeyPermanentlyInvalidatedException) {
        // Le verrouillage de l'écran a changé : la clé ne sert plus. On la
        // recrée ; la page l'enregistre de nouveau et redemande la valeur.
        try { magasin().deleteEntry(alias) } catch (_: Exception) {}
        envoyer(JSONObject().put("id", id).put("erreur", "clé de lecture recréée").put("recree", true))
      } catch (e: Throwable) {
        envoyer(JSONObject().put("id", id).put("erreur", "lecture impossible : ${e.javaClass.simpleName}"))
      }
    }

    /** L'empreinte, ou le code de l'appareil. */
    private fun demander(ok: () -> Unit, ko: (String) -> Unit) {
      if (Build.VERSION.SDK_INT >= 28) {
        val invite = BiometricPrompt.Builder(this@MainActivity)
          .setTitle("Afficher un identifiant")
          .setSubtitle("Valable 5 minutes")
          .apply {
            if (Build.VERSION.SDK_INT >= 30) {
              setAllowedAuthenticators(
                BiometricManager.Authenticators.BIOMETRIC_STRONG or BiometricManager.Authenticators.DEVICE_CREDENTIAL
              )
            } else {
              @Suppress("DEPRECATION")
              setDeviceCredentialAllowed(true)
            }
          }
          .build()
        invite.authenticate(CancellationSignal(), mainExecutor, object : BiometricPrompt.AuthenticationCallback() {
          override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult?) = ok()
          override fun onAuthenticationError(errorCode: Int, errString: CharSequence?) =
            ko(errString?.toString() ?: "authentification annulée")
        })
      } else {
        val km = getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager
        @Suppress("DEPRECATION")
        val intention = km.createConfirmDeviceCredentialIntent("Afficher un identifiant", "Valable 5 minutes")
          ?: return ko("Configure un verrouillage de l'écran pour lire le coffre.")
        enAttente = ok
        refus = ko
        demandeCode.launch(intention)
      }
    }

    fun apresAuthentification(accorde: Boolean) {
      val ok = enAttente
      val ko = refus
      enAttente = null
      refus = null
      if (accorde) ok?.invoke() else ko?.invoke("authentification annulée")
    }

    private fun urlDeLApp(): Boolean {
      var url: String? = null
      val fait = java.util.concurrent.CountDownLatch(1)
      principal.post { url = vueWeb?.url; fait.countDown() }
      fait.await(2, java.util.concurrent.TimeUnit.SECONDS)
      return Uri.parse(url ?: "").host == "tauri.localhost"
    }

    private fun envoyer(evenement: JSONObject) {
      principal.post {
        if (Uri.parse(vueWeb?.url ?: "").host != "tauri.localhost") return@post
        vueWeb?.evaluateJavascript(
          "window.dispatchEvent(new CustomEvent('solo-coffre',{detail:$evenement}))",
          null
        )
      }
    }
  }
}
