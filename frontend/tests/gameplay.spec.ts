import { test, expect } from '@playwright/test';

test('host and mobile player complete a game and recover their sessions', async ({
  browser,
  page: host,
}) => {
  await host.goto('/');
  await host.getByRole('button', { name: /Host a game/ }).click();
  const quiz = {
    schemaVersion: 1,
    title: 'The browser laboratory',
    questions: [
      {
        question: 'Who gives a hoot?',
        timeLimit: 20,
        points: 1000,
        answers: ['Our owl', 'A potato'],
        correctAnswer: 0,
      },
      {
        question: 'What is two plus two?',
        timeLimit: 5,
        points: 1000,
        answers: ['Four', 'A very big owl'],
        correctAnswer: 0,
      },
    ],
  };
  await host
    .getByLabel('Or paste your quiz JSON')
    .fill(JSON.stringify({ ...quiz, schemaVersion: 2 }));
  await host.getByRole('button', { name: /Open the lobby/ }).click();
  await expect(host.getByRole('alert')).toContainText('schemaVersion');
  await host.getByLabel('Or paste your quiz JSON').fill(JSON.stringify(quiz));
  await host.getByRole('button', { name: /Open the lobby/ }).click();
  await expect(host).toHaveURL(/\/host\/\d{6}/);
  const pin = new URL(host.url()).pathname.split('/').pop()!;
  const context = await browser.newContext({
    viewport: { width: 390, height: 844 },
    isMobile: true,
    hasTouch: true,
  });
  const player = await context.newPage();
  let disconnect: (() => void) | undefined;
  await player.routeWebSocket('**/api/ws', (socket) => {
    const upstream = socket.connectToServer();
    disconnect = () => {
      upstream.close();
      socket.close();
    };
  });
  await player.goto(`/join?pin=${pin}`);
  await player.getByLabel('Your nickname').fill('Doctor Hoot');
  await player.getByRole('button', { name: /Let's play/ }).click();
  await expect(host.getByText('Doctor Hoot', { exact: true })).toBeVisible();
  await expect(
    player.getByText('Doctor Hoot', { exact: true }).first(),
  ).toBeVisible();
  // A real socket interruption must recover without a page reload or new nickname.
  disconnect!();
  await expect(player.getByRole('status')).toContainText('Reconnecting');
  await expect(player.getByRole('status')).toHaveCount(0, { timeout: 15_000 });
  await expect(
    host.getByRole('heading', { name: '1 curious mind' }),
  ).toBeVisible();
  await host.reload();
  await expect(
    host.getByRole('button', { name: /Everybody in/ }),
  ).toBeEnabled();
  await host.getByRole('button', { name: /Everybody in/ }).click();
  await expect(
    player.getByRole('heading', { name: 'Who gives a hoot?' }),
  ).toBeVisible();
  await expect(player.getByRole('button', { name: /Our owl/ })).toBeEnabled();
  await context.setOffline(true);
  await player.reload({ waitUntil: 'commit' }).catch(() => {});
  await context.setOffline(false);
  await player.goto(`/play/${pin}`);
  await expect(player.getByRole('button', { name: /Our owl/ })).toBeEnabled();
  await player.getByRole('button', { name: /Our owl/ }).click();
  await expect(player.getByText('Brilliantly done!')).toBeVisible();
  await host.getByRole('button', { name: /See the leaderboard/ }).click();
  await expect(
    player.getByRole('heading', { name: /The pecking/ }),
  ).toBeVisible();
  await host.getByRole('button', { name: /Next question/ }).click();
  await expect(
    player.getByRole('button', { name: /A very big owl/ }),
  ).toBeEnabled();
  await player.getByRole('button', { name: /A very big owl/ }).click();
  await expect(player.getByText('A noble hypothesis!')).toBeVisible();
  await host.getByRole('button', { name: /See the leaderboard/ }).click();
  await host.getByRole('button', { name: /Reveal the podium/ }).click();
  await expect(
    player.getByRole('heading', { name: /What a hoot/ }),
  ).toBeVisible();
  await expect(player.getByText(/You finished/)).toContainText('#1');
  await expect(
    host.getByRole('heading', { name: 'Doctor Hoot' }),
  ).toBeVisible();
  expect(
    await player.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  ).toBe(true);
  host.once('dialog', (dialog) => dialog.accept());
  await host.getByRole('button', { name: 'End game', exact: true }).click();
  await expect(
    player.getByRole('heading', { name: 'Thanks for the hoot.' }),
  ).toBeVisible();
  await context.close();
});

test('a timed-out question gives clear feedback', async ({
  browser,
  request,
}) => {
  const response = await request.post('/api/games', {
    data: {
      schemaVersion: 1,
      title: 'Clock test',
      questions: [
        {
          question: 'Too slow?',
          timeLimit: 5,
          points: 1000,
          answers: ['Yes', 'No'],
          correctAnswer: 0,
        },
      ],
    },
  });
  const { pin, token } = await response.json();
  const context = await browser.newContext({ reducedMotion: 'reduce' });
  const host = await context.newPage();
  await host.goto('/');
  await host.evaluate(
    ({ pin, token }) => sessionStorage.setItem(`openhoot:host:${pin}`, token),
    { pin, token },
  );
  await host.goto(`/host/${pin}`);
  const player = await browser.newPage();
  await player.goto(`/join?pin=${pin}`);
  await player.getByLabel('Your nickname').fill('Sleepy Owl');
  await player.getByRole('button', { name: /Let's play/ }).click();
  await host.getByRole('button', { name: /Everybody in/ }).click();
  await expect(player.getByText('The clock got you!')).toBeVisible({
    timeout: 15_000,
  });
  await expect(
    player.getByRole('button', { name: /Yes, correct answer/ }),
  ).toBeDisabled();
  await host.reload();
  await expect(
    host.getByRole('button', { name: /See the leaderboard/ }),
  ).toBeVisible();
  host.once('dialog', (dialog) => dialog.accept());
  await host.getByRole('button', { name: 'End game', exact: true }).click();
  await expect(
    player.getByRole('heading', { name: 'Thanks for the hoot.' }),
  ).toBeVisible();
  await player.close();
  await context.close();
});
