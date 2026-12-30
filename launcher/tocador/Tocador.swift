// O tocador do "Ouvir junto": uma janela sem moldura, presa ao canto de cima da janela do jogo.
// O launcher o abre e o fecha: quando a entrada dele é solta (ou o launcher cai), ele termina.
import AppKit
import WebKit

#if TESTE
let JOGO = ProcessInfo.processInfo.environment["JOGO"] ?? "br.habbostuff.jogo"
#else
let JOGO = "br.habbostuff.jogo"
#endif
let VAO = 4.0, TITULO = 32.0, CONTORNO = 1.0, VOLUME = "volume"
// O YouTube só aceita o player numa página com endereço. A página vem dentro do app: nada é servido na rede.
let ENDERECO = URL(string: "http://localhost/")!
// O nosso site, que faz a busca (a chave do YouTube fica nele). Quem diz o endereço é o launcher, ao abrir o tocador.
let SITE = ProcessInfo.processInfo.environment["HABBOSTUFF_URL"] ?? "http://127.0.0.1:4310"

#if TESTE
let BILHETE = ProcessInfo.processInfo.environment["BILHETE"] ?? readLine() ?? ""
let AVATAR = ProcessInfo.processInfo.environment["AVATAR"] ?? ""
#else
let BILHETE = readLine() ?? ""
let AVATAR = readLine() ?? ""   // com quem a pessoa está jogando, já em letras simples
#endif

// O teclado é do jogo. A janela só o pega enquanto a pessoa escreve na busca.
final class Painel: NSPanel { var escrevendo = false; override var canBecomeKey: Bool { escrevendo } }
final class Pagina: WKWebView { override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true } }

// A sala do "Ouvir junto", no site. É o app que fala com ela, e não a página: o site recusa pedidos vindos de páginas.
final class Sala: NSObject, URLSessionDataDelegate {
  // A conta da pessoa vem do launcher, na primeira linha da entrada, e só vai para o nosso site.
  static func pedido(_ onde: URL = URL(string: SITE + "/api/juntos")!) -> URLRequest {
    var r = URLRequest(url: onde, timeoutInterval: 10)
    r.httpShouldHandleCookies = false; r.setValue("hs_sessao=" + BILHETE, forHTTPHeaderField: "cookie")
    if !AVATAR.isEmpty { r.setValue(AVATAR, forHTTPHeaderField: "hs-avatar") }
    if let v = ProcessInfo.processInfo.environment["HABBOSTUFF_LAUNCHER"] { r.setValue(v, forHTTPHeaderField: "hs-launcher") }
    return r
  }
  let chegou: (String?) -> Void
  var ligacao: URLSessionDataTask?, resto = Data(), espera = 1.0
  lazy var rede = URLSession(configuration: .ephemeral, delegate: self, delegateQueue: .main)
  init(chegou: @escaping (String?) -> Void) { self.chegou = chegou }

  func ligar(_ sim: Bool) {
    ligacao?.cancel(); ligacao = nil; espera = 1
    if sim { abrir() }
  }
  func abrir() {
    var r = Sala.pedido(); r.timeoutInterval = 60   // o site dá sinal de vida a cada 25 s
    resto = Data(); ligacao = rede.dataTask(with: r); ligacao?.resume()
  }
  func urlSession(_ s: URLSession, dataTask t: URLSessionDataTask, didReceive r: URLResponse, completionHandler vai: @escaping (URLSession.ResponseDisposition) -> Void) {
    vai((r as? HTTPURLResponse)?.statusCode == 200 ? .allow : .cancel)
  }
  func urlSession(_ s: URLSession, dataTask t: URLSessionDataTask, didReceive d: Data) {
    guard t === ligacao else { return }
    espera = 1; resto.append(d)
    while let fim = resto.range(of: Data("\n\n".utf8)) {
      let aviso = String(decoding: resto[resto.startIndex..<fim.lowerBound], as: UTF8.self)
      resto.removeSubrange(resto.startIndex..<fim.upperBound)
      if aviso.hasPrefix("data: ") { chegou(String(aviso.dropFirst(6))) }
    }
  }
  // Caiu: avisa a página e tenta de novo, esperando cada vez mais, até 30 s.
  func urlSession(_ s: URLSession, task t: URLSessionTask, didCompleteWithError e: Error?) {
    guard t === ligacao else { return }
    chegou(nil)
    DispatchQueue.main.asyncAfter(deadline: .now() + espera) { if t === self.ligacao { self.abrir() } }
    espera = min(espera * 2, 30)
  }
}

final class Tocador: NSObject, WKScriptMessageHandler, WKScriptMessageHandlerWithReply {
  let painel = Painel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
  let pagina: Pagina
  lazy var sala = Sala { [pagina] aviso in
    pagina.callAsyncJavaScript("daSala(JSON.parse(aviso))", arguments: ["aviso": aviso ?? "null"], in: nil, in: .page)
  }
  var pronto = false, tamanho = NSSize.zero, quadro = NSSize.zero, janela: CGWindowID = 0, onde = CGRect.zero, parado = 0
  var sumiu: Date?, trocouDeMesa = Date.distantPast, pausado = false

  override init() {
    let c = WKWebViewConfiguration()
    c.mediaTypesRequiringUserActionForPlayback = []
    c.websiteDataStore = .nonPersistent()   // sem cookies do YouTube de uma vez para a outra
    let volume = UserDefaults.standard.object(forKey: VOLUME) as? Int ?? 40
    c.userContentController.addUserScript(WKUserScript(source: "window.volumeGuardado=\(volume)", injectionTime: .atDocumentStart, forMainFrameOnly: true))
    pagina = Pagina(frame: .zero, configuration: c)
    super.init()
    for nome in ["tamanho", "escreve", "pronto", "volume", "sala"] { c.userContentController.add(self, name: nome) }
    for nome in ["musica", "buscar", "agir"] { c.userContentController.addScriptMessageHandler(self, contentWorld: .page, name: nome) }
    pagina.setValue(false, forKey: "drawsBackground")
    painel.contentView = pagina; painel.isOpaque = false; painel.backgroundColor = .clear
    painel.hasShadow = false; painel.hidesOnDeactivate = false; painel.isReleasedWhenClosed = false
    painel.level = .normal; painel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]; painel.title = "Ouvir junto"
    guard let arquivo = Bundle.main.url(forResource: "tocador", withExtension: "html"), let texto = try? String(contentsOf: arquivo, encoding: .utf8) else { exit(1) }
    pagina.loadHTMLString(texto, baseURL: ENDERECO)
    let avisos = NSWorkspace.shared.notificationCenter
    avisos.addObserver(self, selector: #selector(trocouDeApp), name: NSWorkspace.didActivateApplicationNotification, object: nil)
    avisos.addObserver(self, selector: #selector(outraMesa), name: NSWorkspace.activeSpaceDidChangeNotification, object: nil)
    seguir()
  }

  func userContentController(_ u: WKUserContentController, didReceive m: WKScriptMessage) {
    guard m.frameInfo.isMainFrame else { return }
    switch m.name {
    case "escreve": teclado(m.body as? Bool == true)
    case "volume": UserDefaults.standard.set(min(100, max(0, m.body as? Int ?? 40)), forKey: VOLUME)
    case "pronto": pronto = true; mostrar()
    case "sala":
      let sim = m.body as? Bool == true
      sala.ligar(sim)
      // O launcher lê isto para acender o neon de quem está ouvindo.
      contar(sim ? "tocando" : "parado")
    default: if let v = m.body as? [Double], v.count == 2, v[0] > 0, v[1] > 0 { medir(NSSize(width: v[0], height: v[1])) }
    }
  }

  func userContentController(_ u: WKUserContentController, didReceive m: WKScriptMessage, replyHandler: @escaping (Any?, String?) -> Void) {
    guard m.frameInfo.isMainFrame, let texto = m.body as? String, let pedido = pedido(m.name, texto) else { return replyHandler([:], nil) }
    URLSession.shared.dataTask(with: pedido) { dados, resposta, _ in
      let lido = dados.flatMap { try? JSONSerialization.jsonObject(with: $0) as? [String: Any] } ?? [:]
      DispatchQueue.main.async { resposta == nil ? replyHandler(nil, "sem internet") : replyHandler(lido, nil) }
    }.resume()
  }
  func pedido(_ nome: String, _ texto: String) -> URLRequest? {
    guard nome == "agir" else { return nome == "buscar" ? daBusca(texto).map(Sala.pedido) : doVideo(texto).map { URLRequest(url: $0, timeoutInterval: 10) } }
    var r = Sala.pedido()
    r.httpMethod = "POST"; r.httpBody = Data(texto.utf8); r.setValue("application/json", forHTTPHeaderField: "content-type")
    return r
  }
  // Nome e canal de um vídeo, pelo serviço público do YouTube. Não precisa de chave nem gasta busca.
  func doVideo(_ id: String) -> URL? {
    guard id.range(of: "^[A-Za-z0-9_-]{11}$", options: .regularExpression) != nil else { return nil }
    return URL(string: "https://www.youtube.com/oembed?format=json&url=https://www.youtube.com/watch?v=\(id)")
  }
  func daBusca(_ texto: String) -> URL? {
    guard var u = URLComponents(string: SITE + "/api/musicas") else { return nil }
    u.queryItems = [URLQueryItem(name: "q", value: String(texto.prefix(80)))]
    let pergunta = u.percentEncodedQuery   // o "+" passaria como espaço
    u.percentEncodedQuery = pergunta?.replacingOccurrences(of: "+", with: "%2B")
    return u.url
  }

  func contar(_ linha: String) { FileHandle.standardOutput.write(Data("\(linha)\n".utf8)) }

  func medir(_ novo: NSSize) {
    tamanho = novo
    // O jogo põe a chamada logo abaixo.
    contar("altura \(Int(novo.height))")
    // Cresce antes do movimento e só encolhe depois dele: a janela muda de tamanho uma vez, não a cada quadro.
    let maior = NSSize(width: max(novo.width, quadro.width), height: max(novo.height, quadro.height))
    if maior != quadro { quadro = maior; encostar() }
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { if self.tamanho == novo, self.quadro != novo { self.quadro = novo; self.encostar() } }
    mostrar()
  }

  func teclado(_ meu: Bool) {
    guard meu != painel.escrevendo else { return }
    painel.escrevendo = meu
    if meu { painel.makeKey(); painel.makeFirstResponder(pagina) } else { painel.resignKey(); jogo?.activate(options: []) }
  }
  var jogo: NSRunningApplication? { NSRunningApplication.runningApplications(withBundleIdentifier: JOGO).first }

  // A maior janela do jogo, sem precisar de permissão de acessibilidade.
  func achar() -> CGWindowID {
    guard let app = jogo,
          let todas = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] else { return 0 }
    return todas.filter { $0[kCGWindowOwnerPID as String] as? pid_t == app.processIdentifier && $0[kCGWindowLayer as String] as? Int == 0 }
      .max { area($0).width < area($1).width }?[kCGWindowNumber as String] as? CGWindowID ?? 0
  }
  func area(_ j: [String: Any]) -> CGRect { (j[kCGWindowBounds as String] as? NSDictionary).flatMap { CGRect(dictionaryRepresentation: $0) } ?? .zero }

  // Parado, olha 4 vezes por segundo; enquanto a janela anda, 60.
  @objc func seguir() {
    var id = [UnsafeRawPointer(bitPattern: UInt(janela))]
    let j = janela == 0 ? nil : CFArrayCreate(nil, &id, 1, nil).flatMap { CGWindowListCreateDescriptionFromArray($0) as? [[String: Any]] }?.first
    if let j, j[kCGWindowIsOnscreen as String] as? Bool == true {
      let r = area(j)
      if r != onde { onde = r; parado = 0; encostar() } else { parado += 1 }
      sumiu = nil; pausar(false); mostrar()
    } else {
      painel.orderOut(nil); onde = .zero; janela = achar(); parado = janela == 0 ? 100 : 0
      let desde = sumiu ?? Date(); sumiu = desde
      // Minimizado ou escondido, a música para: o YouTube não deixa tocar assim. Em outra mesa do Mac, a janela segue aberta.
      if janela == 0, -desde.timeIntervalSinceNow > 1.5, abs(desde.timeIntervalSince(trocouDeMesa)) > 2 { pausar(true) }
    }
    Timer.scheduledTimer(timeInterval: parado < 30 ? 1.0 / 60 : 0.25, target: self, selector: #selector(seguir), userInfo: nil, repeats: false)
  }

  // Dentro do jogo, no canto de cima à esquerda: ali o quarto só tem parede, e não há nada do próprio jogo.
  func encostar() {
    guard onde != .zero, let chao = NSScreen.screens.first?.frame.maxY else { return }
    let cheia = NSScreen.screens.contains { $0.frame.size == onde.size }   // em tela cheia não há barra de título
    let topo = chao - onde.minY - (cheia ? 0 : TITULO) - VAO + CONTORNO     // o macOS conta de baixo para cima
    painel.setFrame(NSRect(x: onde.minX + VAO - CONTORNO, y: topo - quadro.height, width: quadro.width, height: quadro.height), display: true)
  }

  // Faz parte do jogo. Com o jogo na frente, fica numa camada acima: clicar no quarto não o cobre. Com outro programa na
  // frente, desce para logo acima da janela do jogo, e o que cobre o jogo cobre o tocador também. A música continua.
  func mostrar() {
    guard pronto, onde != .zero else { return painel.orderOut(nil) }
    if naFrente {
      if painel.level != .floating { painel.level = .floating }
      if !painel.isVisible { painel.orderFrontRegardless() }
      return
    }
    if painel.level != .normal { painel.level = .normal }
    let acima = CGWindowListCopyWindowInfo([.optionOnScreenAboveWindow, .excludeDesktopElements], janela) as? [[String: Any]] ?? []
    let vizinha = acima.last { $0[kCGWindowLayer as String] as? Int == 0 }?[kCGWindowNumber as String] as? Int
    if vizinha != painel.windowNumber { painel.order(.above, relativeTo: Int(janela)) }
  }
  var naFrente: Bool {
    #if TESTE
    if let marca = ProcessInfo.processInfo.environment["NA_FRENTE"] { return FileManager.default.fileExists(atPath: marca) }
    #endif
    return NSWorkspace.shared.frontmostApplication?.bundleIdentifier == JOGO
  }
  func pausar(_ sim: Bool) {
    guard sim != pausado, pronto else { return }
    pausado = sim; pagina.evaluateJavaScript("esconder(\(sim))")
  }
  @objc func trocouDeApp(_ n: Notification) {
    parado = 0; mostrar()
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { self.mostrar() }
  }
  @objc func outraMesa(_ n: Notification) { trocouDeMesa = Date() }
}

FileHandle.standardInput.readabilityHandler = { if $0.availableData.isEmpty { exit(0) } }
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let tocador = Tocador()
#if TESTE
app.setActivationPolicy(.regular)
if let js = ProcessInfo.processInfo.environment["JS"] { DispatchQueue.main.asyncAfter(deadline: .now() + 1) { tocador.pagina.evaluateJavaScript(js) } }
#endif
app.run()
