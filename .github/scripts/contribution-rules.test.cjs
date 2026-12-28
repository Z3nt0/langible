const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const rules = require('./contribution-rules.cjs');

const template = fs.readFileSync(path.join(__dirname, '..', 'pull_request_template.md'), 'utf8');
const now = new Date('2026-12-28T12:00:00Z');
const daysAgo = (days) => new Date(now.getTime() - days * 86_400_000).toISOString();

function describe({ problem = 'Sorting an empty list crashed.', change = 'Return early for empty lists.', scope = 'Closes #12', verification = 'cargo test --locked --offline: the new test failed before the fix and passes now.' } = {}) {
  return [
    '## Problem', '', problem, '',
    '## Change', '', change, '',
    '## Scope', '', scope, '',
    '## Verification', '', verification, '',
  ].join('\n');
}

function fakeGitHub({ openPullRequests = [], mergeable = {}, existingLabels = [] } = {}) {
  const calls = [];
  const record = (name, result = {}) => async (params) => {
    calls.push({ name, params });
    return { data: result };
  };
  const notFound = Object.assign(new Error('Not Found'), { status: 404 });
  const github = {
    calls,
    paginate: async (method, params) => (await method(params)).data,
    rest: {
      pulls: {
        list: async (params) => {
          calls.push({ name: 'pulls.list', params });
          return { data: openPullRequests };
        },
        get: async (params) => {
          calls.push({ name: 'pulls.get', params });
          return { data: { number: params.pull_number, mergeable: mergeable[params.pull_number] ?? null } };
        },
        update: record('pulls.update'),
      },
      issues: {
        getLabel: async (params) => {
          calls.push({ name: 'issues.getLabel', params });
          if (!existingLabels.includes(params.name)) throw notFound;
          return { data: { name: params.name } };
        },
        createLabel: record('issues.createLabel'),
        addLabels: record('issues.addLabels'),
        removeLabel: record('issues.removeLabel'),
        createComment: record('issues.createComment'),
      },
    },
  };
  return github;
}

const core = { info() {} };
const repo = { owner: 'Z3nt0', repo: 'langible' };

function pullRequest({ number = 7, login = 'newcomer', association = 'CONTRIBUTOR', body = describe(), labels = [], updatedAt = daysAgo(0), type = 'User' } = {}) {
  return {
    number,
    body,
    user: { login, type },
    author_association: association,
    labels: labels.map((name) => ({ name })),
    updated_at: updatedAt,
  };
}

function context(action, pr) {
  return { repo, payload: { action, pull_request: pr } };
}

const names = (github) => github.calls.map((call) => call.name);

test('parseVouched reads one login per line, ignoring blanks, comment lines, @ and case', () => {
  const vouched = rules.parseVouched('# trusted\n\n@Alice\n  bob  \r\n');
  assert.deepEqual([...vouched].sort(), ['alice', 'bob']);
});

test('the unedited pull request template fails every description rule', () => {
  assert.equal(rules.findDescriptionProblems(template).length, 4);
});

test('a filled description with an issue reference passes', () => {
  assert.deepEqual(rules.findDescriptionProblems(describe()), []);
});

test('an issue URL counts as an issue reference', () => {
  const body = describe({ scope: 'Fixes https://github.com/Z3nt0/langible/issues/40' });
  assert.deepEqual(rules.findDescriptionProblems(body), []);
});

test('the ticked small-fix box replaces the issue reference', () => {
  const body = describe({ scope: '- [x] This is a small fix to an obvious bug, so it has no issue.' });
  assert.deepEqual(rules.findDescriptionProblems(body), []);
});

test('an unticked small-fix box without an issue reference fails', () => {
  const body = describe({ scope: '- [ ] This is a small fix to an obvious bug, so it has no issue.' });
  assert.equal(rules.findDescriptionProblems(body).length, 1);
});

test('text left only inside HTML comments does not fill a section', () => {
  const body = describe({ verification: '<!-- cargo test -->' });
  assert.equal(rules.findDescriptionProblems(body).length, 1);
});

test('a missing body fails every description rule', () => {
  assert.equal(rules.findDescriptionProblems(null).length, 4);
});

test('a fourth open pull request from one author is commented on and closed', async () => {
  const pr = pullRequest({ number: 4 });
  const github = fakeGitHub({ openPullRequests: [1, 2, 3, 4].map((number) => pullRequest({ number })) });
  await rules.checkPullRequest({ github, context: context('opened', pr), core, vouchedText: '' });
  assert.deepEqual(names(github), ['pulls.list', 'issues.createComment', 'pulls.update']);
  assert.equal(github.calls[2].params.state, 'closed');
  assert.equal(github.calls[2].params.pull_number, 4);
});

test('the third open pull request is allowed', async () => {
  const pr = pullRequest({ number: 3 });
  const github = fakeGitHub({ openPullRequests: [1, 2, 3].map((number) => pullRequest({ number })) });
  await rules.checkPullRequest({ github, context: context('opened', pr), core, vouchedText: '' });
  assert.deepEqual(names(github), ['pulls.list']);
});

test('other authors do not count toward the open limit', async () => {
  const pr = pullRequest({ number: 4 });
  const others = [1, 2, 3].map((number) => pullRequest({ number, login: 'someone-else' }));
  const github = fakeGitHub({ openPullRequests: [...others, pr] });
  await rules.checkPullRequest({ github, context: context('opened', pr), core, vouchedText: '' });
  assert.deepEqual(names(github), ['pulls.list']);
});

test('vouched authors skip the open limit but not the description rules', async () => {
  const pr = pullRequest({ number: 4, login: 'Alice', body: template });
  const github = fakeGitHub({ openPullRequests: [1, 2, 3, 4].map((number) => pullRequest({ number, login: 'Alice' })) });
  await rules.checkPullRequest({ github, context: context('opened', pr), core, vouchedText: 'alice\n' });
  assert.deepEqual(names(github), ['issues.getLabel', 'issues.createLabel', 'issues.addLabels', 'issues.createComment']);
});

test('maintainers and bots are not checked', async () => {
  for (const pr of [pullRequest({ association: 'OWNER', body: '' }), pullRequest({ type: 'Bot', body: '' })]) {
    const github = fakeGitHub();
    await rules.checkPullRequest({ github, context: context('opened', pr), core, vouchedText: '' });
    assert.deepEqual(names(github), []);
  }
});

test('an incomplete description is labelled needs-info with a comment listing each problem', async () => {
  const pr = pullRequest({ body: describe({ scope: '', verification: '' }) });
  const github = fakeGitHub({ existingLabels: ['needs-info'] });
  await rules.checkPullRequest({ github, context: context('edited', pr), core, vouchedText: '' });
  assert.deepEqual(names(github), ['issues.getLabel', 'issues.addLabels', 'issues.createComment']);
  assert.deepEqual(github.calls[1].params.labels, ['needs-info']);
  const comment = github.calls[2].params.body;
  assert.match(comment, /Scope/);
  assert.match(comment, /Verification/);
  assert.doesNotMatch(comment, /\*\*Problem\*\*/);
  assert.match(comment, /https:\/\/github\.com\/Z3nt0\/langible\/blob\/main\/CONTRIBUTING\.md#pull-request-rules/);
});

test('an incomplete description that is already labelled is not commented on again', async () => {
  const pr = pullRequest({ body: template, labels: ['needs-info'] });
  const github = fakeGitHub();
  await rules.checkPullRequest({ github, context: context('edited', pr), core, vouchedText: '' });
  assert.deepEqual(names(github), []);
});

test('completing the description removes needs-info', async () => {
  const pr = pullRequest({ labels: ['needs-info'] });
  const github = fakeGitHub();
  await rules.checkPullRequest({ github, context: context('edited', pr), core, vouchedText: '' });
  assert.deepEqual(names(github), ['issues.removeLabel']);
  assert.equal(github.calls[0].params.name, 'needs-info');
});

test('editing a pull request does not recount the open limit', async () => {
  const pr = pullRequest({ number: 4 });
  const github = fakeGitHub({ openPullRequests: [1, 2, 3, 4].map((number) => pullRequest({ number })) });
  await rules.checkPullRequest({ github, context: context('edited', pr), core, vouchedText: '' });
  assert.deepEqual(names(github), []);
});

test('decideSweepAction closes needs-info after three idle days', () => {
  const decide = (days) => rules.decideSweepAction({ labels: ['needs-info'], updatedAt: daysAgo(days), mergeable: true, vouched: false, now });
  assert.equal(decide(2.9), 'none');
  assert.equal(decide(3), 'close-needs-info');
});

test('decideSweepAction labels a conflict, then closes it after seven idle days', () => {
  const decide = (labels, days) => rules.decideSweepAction({ labels, updatedAt: daysAgo(days), mergeable: false, vouched: false, now });
  assert.equal(decide([], 30), 'label-needs-rebase');
  assert.equal(decide(['needs-rebase'], 6.9), 'none');
  assert.equal(decide(['needs-rebase'], 7), 'close-needs-rebase');
});

test('decideSweepAction removes needs-rebase once the conflict is resolved', () => {
  const action = rules.decideSweepAction({ labels: ['needs-rebase'], updatedAt: daysAgo(30), mergeable: true, vouched: false, now });
  assert.equal(action, 'unlabel-needs-rebase');
});

test('decideSweepAction waits while GitHub has not computed mergeability', () => {
  const action = rules.decideSweepAction({ labels: ['needs-rebase'], updatedAt: daysAgo(30), mergeable: null, vouched: false, now });
  assert.equal(action, 'none');
});

test('decideSweepAction never closes a vouched pull request for conflicts', () => {
  const action = rules.decideSweepAction({ labels: ['needs-rebase'], updatedAt: daysAgo(30), mergeable: false, vouched: true, now });
  assert.equal(action, 'none');
});

test('the sweep acts on each pull request and skips maintainers', async () => {
  const openPullRequests = [
    pullRequest({ number: 1, labels: ['needs-info'], updatedAt: daysAgo(4) }),
    pullRequest({ number: 2, updatedAt: daysAgo(1) }),
    pullRequest({ number: 3, labels: ['needs-rebase'], updatedAt: daysAgo(8) }),
    pullRequest({ number: 4, labels: ['needs-rebase'], updatedAt: daysAgo(8) }),
    pullRequest({ number: 5, association: 'OWNER', labels: ['needs-info'], updatedAt: daysAgo(40) }),
  ];
  const github = fakeGitHub({ openPullRequests, mergeable: { 2: false, 3: false, 4: true }, existingLabels: ['needs-rebase'] });
  await rules.sweepPullRequests({ github, context: { repo }, core, vouchedText: '', now });

  const acted = github.calls
    .filter((call) => call.name !== 'pulls.list' && call.name !== 'pulls.get' && call.name !== 'issues.getLabel')
    .map((call) => `${call.name}:${call.params.issue_number ?? call.params.pull_number}`);
  assert.deepEqual(acted, [
    'issues.createComment:1', 'pulls.update:1',
    'issues.addLabels:2', 'issues.createComment:2',
    'issues.createComment:3', 'pulls.update:3',
    'issues.removeLabel:4',
  ]);
  assert.ok(!github.calls.some((call) => call.name === 'pulls.get' && call.params.pull_number === 1));
  assert.ok(!github.calls.some((call) => call.params.pull_number === 5 || call.params.issue_number === 5));
});
