// The installed AU played through Apple's own host stack (AVAudioEngine, rendering offline). First
// with its Rhythm parameter off: a D2 held still, then A2 slid to with D2 held, the mod wheel's
// toot, and the release. Then as it loads, the rhythm on: a D2 played in beats. Checks what it
// hears and exits non-zero when something is off. With a path, also writes what it played as a WAV.
//
//   swift -O crates/chimera-winds-plugin/macos/au_play.swift [--harmonica] [out.wav]
import AVFoundation
import AudioToolbox

let fs = 48000.0

func fourCC(_ s: String) -> OSType { s.utf8.reduce(0) { ($0 << 8) | OSType($1) } }

/// The pitch of a stretch of the output (Hz), from its autocorrelation's highest peak between the
/// lags of `hi` and `lo`, refined between samples.
func pitch(_ x: [Float], _ a: Double, _ b: Double, lo: Double, hi: Double) -> Double {
    let s = x[Int(a * fs)..<Int(b * fs)].map(Double.init)
    let mean = s.reduce(0, +) / Double(s.count)
    let seg = s.map { $0 - mean }
    let (first, last) = (Int(fs / hi), Int(fs / lo))
    var ac = [Double](repeating: 0, count: last + 2)
    for lag in (first - 1)...(last + 1) {
        var sum = 0.0
        for i in 0..<(seg.count - lag) { sum += seg[i] * seg[i + lag] }
        ac[lag] = sum
    }
    let k = (first...last).max { ac[$0] < ac[$1] }!
    let d = 0.5 * (ac[k - 1] - ac[k + 1]) / (ac[k - 1] - 2 * ac[k] + ac[k + 1])
    return fs / (Double(k) + d)
}

func rms(_ x: [Float], _ a: Double, _ b: Double) -> Double {
    let s = x[Int(a * fs)..<Int(b * fs)]
    return (s.reduce(0.0) { $0 + Double($1) * Double($1) } / Double(s.count)).squareRoot()
}

func cents(_ f: Double, _ ref: Double) -> Double { 1200 * log2(f / ref) }

func main() -> Int32 {
    let v1 = CommandLine.arguments.dropFirst().first == "--harmonica-v1"
    let harp = v1 || CommandLine.arguments.dropFirst().first == "--harmonica"
    let output = CommandLine.arguments.dropFirst(harp ? 2 : 1).first
    let desc = AudioComponentDescription(componentType: kAudioUnitType_MusicDevice, componentSubType: fourCC(v1 ? "HrV1" : harp ? "HrLb" : "Didg"),
                                         componentManufacturer: fourCC("Gpix"), componentFlags: 0, componentFlagsMask: 0)
    let engine = AVAudioEngine()
    let inst = AVAudioUnitMIDIInstrument(audioComponentDescription: desc)
    engine.attach(inst)
    let format = AVAudioFormat(standardFormatWithSampleRate: fs, channels: 2)!
    engine.connect(inst, to: engine.mainMixerNode, format: format)
    do {
        try engine.enableManualRenderingMode(.offline, format: format, maximumFrameCount: 512)
        try engine.start()
    } catch {
        print("FAIL: the engine wouldn't start with the AU: \(error)")
        return 1
    }
    print("loaded: \(inst.auAudioUnit.audioUnitName ?? "?") by \(inst.auAudioUnit.manufacturerName ?? "?")")

    let buffer = AVAudioPCMBuffer(pcmFormat: engine.manualRenderingFormat, frameCapacity: 512)!
    var left: [Float] = [], right: [Float] = []
    func render(_ seconds: Double) -> Bool {
        var todo = Int(seconds * fs)
        while todo > 0 {
            let n = AVAudioFrameCount(min(512, todo))
            guard (try? engine.renderOffline(n, to: buffer)) == .success else { return false }
            let ch = buffer.floatChannelData!
            left += UnsafeBufferPointer(start: ch[0], count: Int(n))
            right += UnsafeBufferPointer(start: ch[1], count: Int(n))
            todo -= Int(n)
        }
        return true
    }
    var ok = true
    var still = 0
    var loads: AUValue = 0
    if harp {
        // Draw B4, lower it two semitones, then blow C5. Follow with a short riff.
        ok = render(0.2)
        inst.startNote(71, withVelocity: 103, onChannel: 0)
        ok = ok && render(0.55)
        for step in 1...20 {
            inst.sendPitchBend(UInt16(8192 - 8192 * step / 20), onChannel: 0)
            ok = ok && render(0.01)
        }
        ok = ok && render(0.45)
        inst.stopNote(71, onChannel: 0)
        inst.sendPitchBend(8192, onChannel: 0)
        inst.startNote(72, withVelocity: 110, onChannel: 0)
        ok = ok && render(0.6)
        inst.stopNote(72, onChannel: 0)
        ok = ok && render(0.2)
        for (key, duration, cup) in [(67,0.32,0),(70,0.16,35),(71,0.16,70),(74,0.36,95),
                                      (72,0.28,60),(71,0.16,30),(69,0.16,0),(67,0.72,100)] {
            inst.sendController(1, withValue: UInt8(cup), onChannel: 0)
            inst.startNote(UInt8(key), withVelocity: 102, onChannel: 0)
            ok = ok && render(duration)
            inst.stopNote(UInt8(key), onChannel: 0)
            ok = ok && render(0.025)
        }
        ok = ok && render(1.2)
    } else {
        guard let rhythm = inst.auAudioUnit.parameterTree?.allParameters.first(where: { $0.displayName == "Rhythm" }) else {
            print("FAIL: the AU has no Rhythm parameter")
            return 1
        }
        loads = rhythm.value
        rhythm.value = 0
        ok = render(0.2)
        inst.startNote(38, withVelocity: 120, onChannel: 0)   // D2
        ok = ok && render(2.0)
        inst.startNote(45, withVelocity: 120, onChannel: 0)   // A2, slid to with D2 held
        ok = ok && render(1.5)
        inst.sendController(1, withValue: 100, onChannel: 0)  // the mod wheel: the toot
        ok = ok && render(1.5)
        inst.sendController(1, withValue: 0, onChannel: 0)
        inst.stopNote(45, onChannel: 0)
        inst.stopNote(38, onChannel: 0)
        ok = ok && render(2.5)
        still = left.count
        rhythm.value = 1
        ok = ok && render(0.1)
        inst.startNote(38, withVelocity: 120, onChannel: 0)   // D2 again, in beats
        ok = ok && render(5.0)
        inst.stopNote(38, onChannel: 0)
        ok = ok && render(2.5)
    }
    engine.stop()
    if !ok {
        print("FAIL: a render failed")
        return 1
    }

    if let output = output {
        let url = URL(fileURLWithPath: output)
        if let file = try? AVAudioFile(forWriting: url, settings: format.settings, commonFormat: .pcmFormatFloat32, interleaved: false),
           let all = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(left.count)) {
            all.frameLength = AVAudioFrameCount(left.count)
            left.withUnsafeBufferPointer { all.floatChannelData![0].update(from: $0.baseAddress!, count: left.count) }
            right.withUnsafeBufferPointer { all.floatChannelData![1].update(from: $0.baseAddress!, count: right.count) }
            do { try file.write(from: all) } catch { print(error); return 1 }
            print("wrote \(url.path)")
        } else { return 1 }
    }

    var failed = 0
    func check(_ pass: Bool, _ what: String) {
        print("\(pass ? "ok  " : "FAIL") \(what)")
        if !pass { failed += 1 }
    }
    if harp {
        check(left == right && left.allSatisfy { $0.isFinite }, "finite matching channels")
        check(left.prefix(9600).allSatisfy { $0 == 0 }, "silent before note")
        for (a,b,hz) in [(0.42,0.72,493.88),(1.12,1.38,440.0),(1.65,1.97,523.25)] {
            let f = pitch(left, a, b, lo: 320, hi: 700)
            check(abs(cents(f,hz)) < 15, String(format: "%.2f Hz expected %.2f", f, hz))
        }
        check(left.map(abs).max()! < 1, "peak below full scale")
        check(left.suffix(4800).allSatisfy { $0 == 0 }, "silence after release")
        return failed == 0 ? 0 : 1
    }
    let end = Double(still) / fs
    check(loads == 1, "the rhythm is on as it loads")
    let before = left[..<Int(0.2 * fs)].map(abs).max()!
    check(before == 0, String(format: "silent before the first note (peak %.1e)", before))
    check(left == right, "the same on both channels")
    let d2 = pitch(left, 1.8, 2.2, lo: 40, hi: 600)
    check(abs(cents(d2, 73.416)) < 15, String(format: "D2 at %.2f Hz (%+.1f ct)", d2, cents(d2, 73.416)))
    let a2 = pitch(left, 3.4, 3.7, lo: 40, hi: 600)
    check(abs(cents(a2, 110.0)) < 15, String(format: "the slide to A2 at %.2f Hz (%+.1f ct)", a2, cents(a2, 110.0)))
    let toot = pitch(left, 4.9, 5.2, lo: 150, hi: 600)
    check(toot / a2 > 2.2 && toot / a2 < 2.5, String(format: "the mod wheel's toot at %.2f Hz, %.2f times A2", toot, toot / a2))
    let (drone, accent) = (rms(left, 3.4, 3.7), rms(left, 4.9, 5.2))
    let db = 20 * log10(accent / drone)
    check(db > 0 && db < 7.5, String(format: "the toot %+.1f dB over the drone", db))
    let peak = left.map(abs).max()!
    check(peak < 0.75, String(format: "below the voice's limiter (peak %.2f)", peak))
    let tail = left[Int((end - 0.3) * fs)..<still].map(abs).max()!
    check(tail == 0, String(format: "silent after the release (peak %.1e)", tail))
    // the rhythm: how far the level of each 30 ms moves, every 5 ms, from half a second in
    func movement(_ a: Double, _ b: Double) -> Double {
        let levels = stride(from: a, to: b - 0.03, by: 0.005).map { 20 * log10(rms(left, $0, $0 + 0.03) + 1e-6) }
        let mean = levels.reduce(0, +) / Double(levels.count)
        return (levels.reduce(0) { $0 + ($1 - mean) * ($1 - mean) } / Double(levels.count)).squareRoot()
    }
    let beats = movement(end + 0.6, end + 5.1)
    check(beats > 1.5, String(format: "a held key is played in beats (its level moves %.1f dB)", beats))
    let held = movement(1.0, 2.2)
    check(held < 0.5, String(format: "and held still with the rhythm off (%.2f dB)", held))
    let last = left[(left.count - Int(0.3 * fs))...].map(abs).max()!
    check(last == 0, String(format: "silent after the rhythm's release (peak %.1e)", last))
    return failed == 0 ? 0 : 1
}

exit(main())
