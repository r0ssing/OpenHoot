import { useEffect, useState, type FormEvent } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { QRCodeSVG } from 'qrcode.react';
import { getToken, saveToken, useGame, type Role } from './connection/useGame';
import type { Snapshot } from './generated/Snapshot';
import sample from '../../examples/giraffes.json';

const symbols = ['▲', '◆', '●', '■'];
function navigate(path: string) {
  history.pushState(null, '', path);
  window.dispatchEvent(new PopStateEvent('popstate'));
}
let sequence = 0;
// Correlation IDs are not credentials; this also works on plain-HTTP LAN hosts.
function requestId() {
  return `${Date.now()}-${++sequence}`;
}
function Owl({ small = false }: { small?: boolean }) {
  return (
    <img
      className={small ? 'owl small-owl' : 'owl'}
      src="/mascot.png"
      alt="OpenHoot's eccentric scientist owl"
    />
  );
}
function ErrorNotice({ message }: { message: string }) {
  return message ? (
    <div className="notice error" role="alert">
      {message}
    </div>
  ) : null;
}

export function App() {
  const [path, setPath] = useState(location.pathname);
  const [nickname, setNickname] = useState<string>();
  useEffect(() => {
    const change = () => setPath(location.pathname);
    window.addEventListener('popstate', change);
    return () => window.removeEventListener('popstate', change);
  }, []);
  const match = path.match(/^\/(host|play)\/(\d{6})$/);
  const role: Role = match?.[1] === 'host' ? 'host' : 'player';
  const canPlay =
    match && (getToken(match[2], role) || (role === 'player' && nickname));
  return (
    <div className="app-shell">
      <header className="site-header">
        <a
          className="wordmark"
          href="/"
          onClick={(e) => {
            e.preventDefault();
            navigate('/');
          }}
          aria-label="OpenHoot home"
        >
          open<span>hoot</span>
          <span className="brand-dot">✳</span>
        </a>
        <span className="header-note">LESS LIMITS. MORE HOOT.</span>
        <a
          className="source-link"
          href="https://github.com/r0ssing/OpenHoot"
          target="_blank"
          rel="noreferrer"
        >
          Open source ↗
        </a>
      </header>
      <main>
        {canPlay ? (
          <Game
            key={`${role}:${match[2]}`}
            pin={match[2]}
            role={role}
            nickname={nickname}
          />
        ) : path === '/host' ? (
          <ImportQuiz />
        ) : path === '/join' || match ? (
          <Join
            initialPin={
              match?.[2] ??
              new URLSearchParams(location.search).get('pin') ??
              ''
            }
            onJoin={(pin, name) => {
              setNickname(name);
              navigate(`/play/${pin}`);
            }}
          />
        ) : (
          <Landing />
        )}
      </main>
      <footer>
        Free to play. Free to host. Free to modify.{' '}
        <span>Made for curious minds.</span>
      </footer>
    </div>
  );
}

function Landing() {
  return (
    <div className="landing">
      <section className="hero-copy">
        <div className="eyebrow">
          <span className="live-dot" /> THE QUIZ LAB IS OPEN
        </div>
        <h1>
          Big brains.
          <br />
          Bigger <span className="orange-text">hoot.</span>
        </h1>
        <p className="lede">
          Turn a room full of people into a room full of <em>“I knew that!”</em>{' '}
          Live quizzes, a little friendly chaos, and absolutely no paywalls.
        </p>
        <div className="hero-actions">
          <button className="button primary" onClick={() => navigate('/join')}>
            Join a game <span>↗</span>
          </button>
          <button
            className="button secondary"
            onClick={() => navigate('/host')}
          >
            Host a game <span>＋</span>
          </button>
        </div>
        <div className="hero-footnote">
          NO ACCOUNTS. NO INSTALLS. JUST ONE GAME PIN.
        </div>
      </section>
      <section
        className="hero-art"
        aria-label="Meet your delightfully eccentric quizmaster"
      >
        <div className="orbit orbit-one" />
        <div className="orbit orbit-two" />
        <span className="art-star star-one" aria-hidden="true">
          ✳
        </span>
        <span className="art-star star-two" aria-hidden="true">
          ✦
        </span>
        <motion.div
          animate={{ y: [0, -10, 0], rotate: [-1, 1, -1] }}
          transition={{ duration: 6, repeat: Infinity }}
        >
          <Owl />
        </motion.div>
        <span className="sticker">
          100% free.
          <br />
          200% owl.
        </span>
      </section>
      <section className="how-it-works" aria-label="How it works">
        <div>
          <span className="step-number">01</span>
          <h2>Bring your curiosity.</h2>
          <p>Join from any browser. Your phone is your buzzer.</p>
        </div>
        <div>
          <span className="step-number">02</span>
          <h2>Trust your instincts.</h2>
          <p>Pick your answer. Beat the clock. Surprise yourself.</p>
        </div>
        <div>
          <span className="step-number">03</span>
          <h2>Make some noise.</h2>
          <p>Climb the leaderboard. Give the winner a hoot.</p>
        </div>
      </section>
    </div>
  );
}

function Join({
  initialPin,
  onJoin,
}: {
  initialPin: string;
  onJoin: (pin: string, nickname: string) => void;
}) {
  const [pin, setPin] = useState(initialPin);
  const [name, setName] = useState('');
  function submit(e: FormEvent) {
    e.preventDefault();
    onJoin(pin, name.trim());
  }
  return (
    <section className="form-page join-page">
      <div className="eyebrow">YOUR NEXT GREAT GUESS STARTS HERE</div>
      <h1>
        You're in
        <br />
        good <span className="orange-text">hoot.</span>
      </h1>
      <form className="panel join-form" onSubmit={submit}>
        <label htmlFor="pin">Game PIN</label>
        <input
          id="pin"
          className="pin-input"
          value={pin}
          onChange={(e) =>
            setPin(e.target.value.replace(/\D/g, '').slice(0, 6))
          }
          inputMode="numeric"
          autoComplete="off"
          placeholder="123456"
          pattern="[0-9]{6}"
          required
          autoFocus={!initialPin}
        />
        <label htmlFor="nickname">Your nickname</label>
        <input
          id="nickname"
          value={name}
          onChange={(e) => setName(e.target.value)}
          placeholder="Professor Hoot"
          maxLength={24}
          required
          pattern=".*\S.*"
          autoComplete="nickname"
          autoFocus={!!initialPin}
        />
        <button className="button primary full" type="submit">
          Let's play <span>↗</span>
        </button>
        <p className="muted small">
          Find the six-digit PIN on your host's screen.
        </p>
      </form>
    </section>
  );
}

function ImportQuiz() {
  const [json, setJson] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  async function create(e: FormEvent) {
    e.preventDefault();
    setError('');
    let quiz: unknown;
    try {
      quiz = JSON.parse(json);
    } catch {
      setError(
        'That is not valid JSON. Check quotation marks, commas and brackets.',
      );
      return;
    }
    setBusy(true);
    try {
      const response = await fetch('/api/games', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(quiz),
      });
      const result = await response.json();
      if (!response.ok)
        throw new Error(result.error ?? 'Could not create game.');
      saveToken(result.pin, 'host', result.token);
      navigate(`/host/${result.pin}`);
    } catch (e) {
      setError(
        e instanceof Error ? e.message : 'Connection failed. Please try again.',
      );
    } finally {
      setBusy(false);
    }
  }
  return (
    <section className="form-page import-page">
      <div className="eyebrow">A LITTLE PREPARATION. A LOT OF FUN.</div>
      <h1>
        Your quiz.
        <br />
        Our <span className="orange-text">laboratory.</span>
      </h1>
      <p className="lede">
        Bring a JSON quiz. We'll bring the friendly competition.
      </p>
      <form className="panel" onSubmit={create}>
        <div className="import-tools">
          <label className="button secondary file-label">
            Import JSON
            <input
              type="file"
              accept=".json,application/json"
              onChange={async (e) => {
                const file = e.target.files?.[0];
                if (!file) return;
                if (file.size > 256 * 1024) {
                  setError('Quiz files must be smaller than 256 KiB.');
                  return;
                }
                setJson(await file.text());
                setError('');
              }}
            />
          </label>
          <button
            className="text-button"
            type="button"
            onClick={() => {
              setJson(JSON.stringify(sample, null, 2));
              setError('');
            }}
          >
            Try the giraffe quiz ↗
          </button>
        </div>
        <label htmlFor="quiz-json">Or paste your quiz JSON</label>
        <textarea
          id="quiz-json"
          value={json}
          onChange={(e) => setJson(e.target.value)}
          placeholder={
            '{\n  "schemaVersion": 1,\n  "title": "My brilliant quiz",\n  "questions": […]\n}'
          }
          spellCheck={false}
          required
          maxLength={262144}
        />
        <ErrorNotice message={error} />
        <button className="button primary full" disabled={busy || !json.trim()}>
          {busy ? 'Preparing the lab…' : 'Open the lobby'} <span>↗</span>
        </button>
        <p className="muted small">
          One correct answer. 2–4 choices. Zero fuss.{' '}
          <a
            href="https://github.com/r0ssing/OpenHoot/blob/main/docs/quiz-format.md"
            target="_blank"
            rel="noreferrer"
          >
            Quiz format ↗
          </a>
        </p>
      </form>
    </section>
  );
}

function Game({
  pin,
  role,
  nickname,
}: {
  pin: string;
  role: Role;
  nickname?: string;
}) {
  const { state, receivedAt, status, error, closed, busy, send } = useGame(
    pin,
    role,
    nickname,
  );
  const [sound, setSound] = useState(false);
  const [audio, setAudio] = useState<AudioContext>();
  const host = role === 'host';
  const online = status === 'Connected' && !closed;
  useEffect(() => {
    if (!sound || !audio || state?.phase !== 'results') return;
    const positive = host || !!state.personal?.gained;
    [0, 0.12, 0.24].forEach((delay, i) => {
      const oscillator = audio.createOscillator();
      const volume = audio.createGain();
      oscillator.type = 'sine';
      oscillator.frequency.value = positive
        ? [440, 554, 660][i]
        : [330, 294, 262][i];
      volume.gain.setValueAtTime(0.06, audio.currentTime + delay);
      volume.gain.exponentialRampToValueAtTime(
        0.001,
        audio.currentTime + delay + 0.2,
      );
      oscillator.connect(volume);
      volume.connect(audio.destination);
      oscillator.start(audio.currentTime + delay);
      oscillator.stop(audio.currentTime + delay + 0.2);
    });
    // Sound plays once per results phase, not on presence updates.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [state?.phase, state?.question?.id, sound, audio]);
  useEffect(
    () => () => {
      void audio?.close();
    },
    [audio],
  );
  function advance() {
    if (state)
      send({
        type: state.phase === 'lobby' ? 'start' : 'continue',
        request_id: requestId(),
        revision: state.revision,
      });
  }
  return (
    <section className={`game-page ${host ? 'host-view' : 'player-view'}`}>
      <div className="game-topbar">
        <span className="pill">
          {host ? 'QUIZMASTER' : 'PLAYER'} <span className="muted">/</span>{' '}
          {pin}
        </span>
        <div className="game-tools">
          <button
            className="text-button"
            aria-pressed={sound}
            onClick={() => {
              if (!audio) setAudio(new AudioContext());
              else void audio.resume();
              setSound(!sound);
            }}
          >
            Sound {sound ? 'on' : 'off'}
          </button>
          {host && (
            <button
              className="text-button"
              onClick={() => {
                if (document.fullscreenElement) void document.exitFullscreen();
                else void document.documentElement.requestFullscreen?.();
              }}
            >
              Fullscreen
            </button>
          )}
        </div>
      </div>
      {!online && (
        <div className="notice" role="status">
          {status}
          {!closed && ' Your place is saved.'}
        </div>
      )}
      <ErrorNotice message={error} />
      {state && !closed ? (
        <>
          {!state.host_connected && !host && (
            <div className="notice" role="status">
              Your host is reconnecting. Hang tight—the game is saved.
            </div>
          )}
          <AnimatePresence mode="wait">
            <motion.div
              key={`${state.phase}:${state.question?.id}`}
              initial={{ opacity: 0, y: 18 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -12 }}
              transition={{ duration: 0.2 }}
            >
              {state.phase === 'lobby' ? (
                <Lobby state={state} host={host} />
              ) : state.phase === 'leaderboard' ? (
                <Leaderboard state={state} />
              ) : state.phase === 'podium' ? (
                <Podium state={state} />
              ) : (
                <QuestionView
                  state={state}
                  host={host}
                  receivedAt={receivedAt}
                  disabled={!online || busy}
                  onAnswer={(answer) =>
                    send({
                      type: 'answer',
                      request_id: requestId(),
                      question_id: state.question!.id,
                      answer,
                    })
                  }
                />
              )}
            </motion.div>
          </AnimatePresence>
          {host &&
            ['lobby', 'results', 'leaderboard'].includes(state.phase) && (
              <div className="host-controls">
                <button
                  className="button primary"
                  onClick={advance}
                  disabled={
                    !online ||
                    busy ||
                    (state.phase === 'lobby' && !state.standings.length)
                  }
                >
                  {state.phase === 'lobby'
                    ? 'Everybody in? Let’s go'
                    : state.phase === 'results'
                      ? 'See the leaderboard'
                      : state.question!.id + 1 === state.question_count
                        ? 'Reveal the podium'
                        : 'Next question'}{' '}
                  <span>→</span>
                </button>
              </div>
            )}
          {!host && state.personal && state.phase !== 'lobby' && (
            <div className="personal-bar">
              <span>
                {
                  state.standings.find((p) => p.id === state.personal!.id)
                    ?.nickname
                }
              </span>
              <strong>{state.personal.score.toLocaleString()} pts</strong>
              <span>#{state.personal.rank}</span>
            </div>
          )}
          {host && (
            <div className="end-game">
              <button
                className="text-button"
                disabled={!online}
                onClick={() => {
                  if (confirm('End this game for everyone?'))
                    send({ type: 'end', request_id: requestId() });
                }}
              >
                End game
              </button>
            </div>
          )}
        </>
      ) : closed ? (
        <div className="empty-state">
          <Owl small />
          <h1>Thanks for the hoot.</h1>
          <button className="button primary" onClick={() => navigate('/')}>
            Back to the lab →
          </button>
          {!host && (
            <button
              className="text-button"
              onClick={() => {
                sessionStorage.removeItem(`openhoot:player:${pin}`);
                navigate(`/join?pin=${pin}`);
              }}
            >
              Try another nickname
            </button>
          )}
        </div>
      ) : (
        <div className="empty-state">
          <Owl small />
          <h2>Warming up the laboratory…</h2>
        </div>
      )}
    </section>
  );
}

function Lobby({ state, host }: { state: Snapshot; host: boolean }) {
  const joinUrl = `${location.origin}/join?pin=${state.pin}`;
  return (
    <>
      <div className="lobby-heading">
        <div className="eyebrow">
          {host ? 'GATHER YOUR BRILLIANT MINDS' : 'YOU’RE IN. GET CURIOUS.'}
        </div>
        <h1>
          {host ? 'The room is' : 'Wait for it…'}
          {host && (
            <>
              <br />
              <span className="orange-text">warming up.</span>
            </>
          )}
        </h1>
        <p className="lede">{state.title}</p>
      </div>
      {host ? (
        <div className="join-board panel">
          <div>
            <div className="eyebrow">
              JOIN AT <span className="join-address">{location.host}/join</span>
            </div>
            <div className="game-pin" aria-label={`Game PIN ${state.pin}`}>
              {state.pin.slice(0, 3)}
              <span> </span>
              {state.pin.slice(3)}
            </div>
            <p className="muted">
              or scan the code. No secret handshake required.
            </p>
            <button
              className="text-button"
              onClick={async (e) => {
                try {
                  await navigator.clipboard.writeText(joinUrl);
                  (e.target as HTMLElement).textContent = 'Copied!';
                } catch {
                  prompt('Copy this joining link', joinUrl);
                }
              }}
            >
              Copy invite link ↗
            </button>
          </div>
          <div className="qr-code">
            <QRCodeSVG
              value={joinUrl}
              size={160}
              level="M"
              title="Scan to join this game"
            />
          </div>
        </div>
      ) : (
        <div className="player-wait">
          <motion.div
            animate={{ rotate: [-3, 3, -3] }}
            transition={{ duration: 4, repeat: Infinity }}
          >
            <Owl small />
          </motion.div>
          <p>
            You're{' '}
            <strong>
              {
                state.standings.find((p) => p.id === state.personal?.id)
                  ?.nickname
              }
            </strong>
            . The quizmaster will start things soon.
          </p>
        </div>
      )}
      <div className="roster-heading">
        <h2>
          {state.standings.length} curious{' '}
          {state.standings.length === 1 ? 'mind' : 'minds'}
        </h2>
        <span className="muted">
          <span className="live-dot" /> Live lobby
        </span>
      </div>
      <div className="roster" aria-live="polite">
        {state.standings.map((player, i) => (
          <motion.div
            initial={{ scale: 0.8, opacity: 0 }}
            animate={{ scale: 1, opacity: 1 }}
            className={`player-chip chip-${i % 4}`}
            key={player.id}
          >
            <span aria-hidden="true">{symbols[i % 4]}</span>
            <span>{player.nickname}</span>
            {!player.connected && <span className="muted"> · away</span>}
          </motion.div>
        ))}
        {!state.standings.length && (
          <p className="muted">The first brilliant mind is on its way…</p>
        )}
      </div>
    </>
  );
}

function Countdown({
  state,
  receivedAt,
}: {
  state: Snapshot;
  receivedAt: number;
}) {
  const [now, setNow] = useState(performance.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(performance.now()), 100);
    return () => clearInterval(timer);
  }, []);
  const remaining = Math.max(
    0,
    (state.deadline ?? state.server_time) -
      state.server_time -
      (now - receivedAt),
  );
  const total =
    state.phase === 'reveal' ? 3000 : (state.question?.time_limit ?? 20) * 1000;
  return (
    <div
      className={`countdown ${remaining < 5000 && state.phase === 'answering' ? 'urgent' : ''}`}
      role="timer"
      aria-label={`${Math.ceil(remaining / 1000)} seconds remaining`}
      style={{
        background: `conic-gradient(currentColor ${(remaining / total) * 360}deg, #393447 0deg)`,
      }}
    >
      <span>{Math.ceil(remaining / 1000)}</span>
    </div>
  );
}

function QuestionView({
  state,
  host,
  receivedAt,
  disabled,
  onAnswer,
}: {
  state: Snapshot;
  host: boolean;
  receivedAt: number;
  disabled: boolean;
  onAnswer: (answer: number) => void;
}) {
  const q = state.question!;
  const results = state.phase === 'results';
  const answered = state.personal?.answer != null;
  const correct = results && state.personal?.answer === state.correct_answer;
  return (
    <div className="question-view">
      <div className="question-meta">
        <span className="eyebrow">
          QUESTION {q.id + 1}{' '}
          <span className="muted">/ {state.question_count}</span>
        </span>
        {!results && <Countdown state={state} receivedAt={receivedAt} />}
        {results && <span className="pill">THE RESULTS ARE IN</span>}
      </div>
      <h1 className="question-title">{q.text}</h1>
      {state.phase === 'reveal' ? (
        <div className="reveal-stage">
          <motion.div initial={{ scale: 0.8 }} animate={{ scale: 1 }}>
            <Owl small />
          </motion.div>
          <h2>Brains at the ready.</h2>
          <p className="muted">Here come your choices…</p>
        </div>
      ) : (
        <>
          {results && !host && (
            <div
              className={`answer-feedback ${correct ? 'correct' : 'incorrect'}`}
              role="status"
            >
              <motion.img
                className="feedback-owl"
                src="/mascot.png"
                alt={
                  correct
                    ? 'The owl celebrates your discovery'
                    : 'The owl encourages another experiment'
                }
                animate={
                  correct
                    ? { rotate: [-8, 8, 0], y: [0, -12, 0] }
                    : { rotate: [-8, 0] }
                }
                transition={{ duration: 0.6 }}
              />
              <strong>
                {correct
                  ? 'Brilliantly done!'
                  : state.personal?.answer == null
                    ? 'The clock got you!'
                    : 'A noble hypothesis!'}
              </strong>
              <span>
                {correct
                  ? `+${state.personal?.gained} points. That's a proper hoot.`
                  : 'Every great scientist keeps experimenting.'}
              </span>
            </div>
          )}
          {!results && answered && !host && (
            <div className="notice locked" role="status">
              ✓ Answer locked in. Let's see how that hypothesis holds up…
            </div>
          )}
          <div className="answer-grid">
            {q.answers.map((answer, i) => {
              const isCorrect = results && state.correct_answer === i;
              const chosen = state.personal?.answer === i;
              return (
                <button
                  key={i}
                  className={`answer answer-${i} ${results && !isCorrect ? 'dimmed' : ''} ${isCorrect ? 'is-correct' : ''} ${chosen ? 'chosen' : ''}`}
                  disabled={host || disabled || results || answered}
                  onClick={() => onAnswer(i)}
                  aria-label={`${symbols[i]} ${answer}${isCorrect ? ', correct answer' : ''}${chosen ? ', your answer' : ''}`}
                >
                  <span className="answer-symbol" aria-hidden="true">
                    {symbols[i]}
                  </span>
                  <span className="answer-text">{answer}</span>
                  {results && (
                    <span className="answer-result">
                      {isCorrect && <b>✓</b>} {state.distribution?.[i]}{' '}
                      <span className="small">votes</span>
                    </span>
                  )}
                  {chosen && <span className="chosen-label">Your pick</span>}
                </button>
              );
            })}
          </div>
          <div className="question-bottom">
            <span>
              {state.answered_count} / {state.standings.length} answers locked
              in
            </span>
            <span>
              {results
                ? host
                  ? 'Good science. Great guessing.'
                  : 'Waiting for the quizmaster…'
                : host
                  ? 'Trust the process. And the timer.'
                  : 'Quick thinking earns more points.'}
            </span>
          </div>
        </>
      )}
    </div>
  );
}

function Leaderboard({ state }: { state: Snapshot }) {
  return (
    <section className="leaderboard">
      <div className="eyebrow">A LITTLE FRIENDLY COMPETITION</div>
      <h1>
        The pecking <span className="orange-text">order.</span>
      </h1>
      <p className="lede">
        {state.question!.id + 1 === state.question_count
          ? 'All questions answered. Who gets the final hoot?'
          : 'Still plenty of room for a plot twist.'}
      </p>
      <ol className="ranking-list">
        {state.standings.slice(0, 10).map((p) => (
          <motion.li
            layout
            key={p.id}
            transition={{ type: 'spring', stiffness: 200, damping: 25 }}
            className={p.id === state.personal?.id ? 'is-you' : ''}
          >
            <span className="rank">{p.rank === 1 ? '✳' : p.rank}</span>
            <strong>
              {p.nickname} {p.id === state.personal?.id && <small>(you)</small>}
            </strong>
            <span className="rank-score">
              {p.score.toLocaleString()} <small>pts</small>
            </span>
          </motion.li>
        ))}
      </ol>
      {state.standings.length > 10 && (
        <p className="muted">
          Showing the top 10 of {state.standings.length} curious minds.
        </p>
      )}
    </section>
  );
}

function Podium({ state }: { state: Snapshot }) {
  return (
    <section className="podium-scene">
      <div className="confetti" aria-hidden="true">
        {Array.from({ length: 28 }, (_, i) => (
          <i
            key={i}
            style={{
              left: `${i * 3.7}%`,
              animationDelay: `${(i % 7) * 0.3}s`,
              background: ['#ff7848', '#b6a0fa', '#d4ed80', '#6ed9ce'][i % 4],
            }}
          />
        ))}
      </div>
      <div className="eyebrow">EXPERIMENT COMPLETE. LEGENDS CREATED.</div>
      <h1>
        What a <span className="orange-text">hoot.</span>
      </h1>
      <p className="lede">A standing ovation for these brilliant minds.</p>
      <div className="podium">
        {[1, 0, 2]
          .filter((i) => state.standings[i])
          .map((i) => {
            const p = state.standings[i];
            return (
              <motion.div
                className={`podium-place place-${i + 1}`}
                key={p.id}
                initial={{ y: 100, opacity: 0 }}
                animate={{ y: 0, opacity: 1 }}
                transition={{
                  delay: i === 0 ? 1 : i === 1 ? 0.5 : 0.1,
                  type: 'spring',
                  damping: 18,
                }}
              >
                <span className="podium-symbol" aria-hidden="true">
                  {i === 0 ? '✳' : symbols[i]}
                </span>
                <h2>{p.nickname}</h2>
                <p>{p.score.toLocaleString()} pts</p>
                <div className="podium-block">{p.rank}</div>
              </motion.div>
            );
          })}
      </div>
      {state.personal && (
        <p className="podium-personal">
          You finished <strong>#{state.personal.rank}</strong> with{' '}
          <strong>{state.personal.score.toLocaleString()} points.</strong>{' '}
          Curiosity looks good on you.
        </p>
      )}
      <button className="button secondary" onClick={() => navigate('/')}>
        Another round? Back to the lab ↗
      </button>
    </section>
  );
}
