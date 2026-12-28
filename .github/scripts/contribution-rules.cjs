const fs = require('node:fs');

const OPEN_PULL_REQUEST_LIMIT = 3;
const NEEDS_INFO_IDLE_DAYS = 3;
const NEEDS_REBASE_IDLE_DAYS = 7;
const DAY_MS = 86_400_000;
const MAINTAINER_ASSOCIATIONS = new Set(['OWNER', 'MEMBER', 'COLLABORATOR']);

const LABELS = {
  needsInfo: {
    name: 'needs-info',
    color: 'd93f0b',
    description: 'The pull request description is missing required sections',
  },
  needsRebase: {
    name: 'needs-rebase',
    color: 'fbca04',
    description: 'The pull request conflicts with its base branch',
  },
};

const ISSUE_REFERENCE = /(?:^|[\s(])#\d+\b|https:\/\/github\.com\/[\w.-]+\/[\w.-]+\/issues\/\d+/;
const SMALL_FIX_TICKED = /^\s*[-*]\s*\[[xX]\]\s*This is a small fix to an obvious bug/m;

function readVouched(path = '.github/VOUCHED') {
  return fs.readFileSync(path, 'utf8');
}

function parseVouched(text) {
  return new Set(
    text
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter((line) => line && !line.startsWith('#'))
      .map((line) => line.replace(/^@/, '').toLowerCase()),
  );
}

function sectionText(markdown, heading) {
  const lines = markdown.split(/\r?\n/);
  const start = lines.findIndex((line) => line.trim().toLowerCase() === `## ${heading.toLowerCase()}`);
  if (start === -1) return '';
  const rest = lines.slice(start + 1);
  const end = rest.findIndex((line) => line.startsWith('## '));
  return (end === -1 ? rest : rest.slice(0, end)).join('\n').trim();
}

function findDescriptionProblems(body) {
  const text = (body ?? '').replace(/<!--[\s\S]*?-->/g, '');
  const problems = [];
  if (!sectionText(text, 'Problem')) {
    problems.push('Describe the bug or agreed spec under **Problem**.');
  }
  if (!sectionText(text, 'Change')) {
    problems.push('Explain how the change solves it under **Change**.');
  }
  if (!ISSUE_REFERENCE.test(text) && !SMALL_FIX_TICKED.test(text)) {
    problems.push('Link the issue under **Scope**, or tick the small-fix box if this is a small fix to an obvious bug.');
  }
  if (!sectionText(text, 'Verification')) {
    problems.push('List the commands you ran and what you saw under **Verification**.');
  }
  return problems;
}

function idleDays(updatedAt, now) {
  return (now.getTime() - new Date(updatedAt).getTime()) / DAY_MS;
}

function decideSweepAction({ labels, updatedAt, mergeable, vouched, now }) {
  const idle = idleDays(updatedAt, now);
  if (labels.includes(LABELS.needsInfo.name) && idle >= NEEDS_INFO_IDLE_DAYS) return 'close-needs-info';
  if (vouched || mergeable === null || mergeable === undefined) return 'none';
  const labelled = labels.includes(LABELS.needsRebase.name);
  if (mergeable === false) {
    if (!labelled) return 'label-needs-rebase';
    return idle >= NEEDS_REBASE_IDLE_DAYS ? 'close-needs-rebase' : 'none';
  }
  return labelled ? 'unlabel-needs-rebase' : 'none';
}

function isExempt(pullRequest) {
  return pullRequest.user?.type === 'Bot' || MAINTAINER_ASSOCIATIONS.has(pullRequest.author_association);
}

function labelNames(pullRequest) {
  return (pullRequest.labels ?? []).map((label) => label.name);
}

async function ensureLabel(github, repo, label) {
  try {
    await github.rest.issues.getLabel({ ...repo, name: label.name });
  } catch (error) {
    if (error.status !== 404) throw error;
    await github.rest.issues.createLabel({ ...repo, ...label });
  }
}

async function addLabel(github, repo, number, label) {
  await ensureLabel(github, repo, label);
  await github.rest.issues.addLabels({ ...repo, issue_number: number, labels: [label.name] });
}

function contributingLink(repo) {
  return `[CONTRIBUTING.md](https://github.com/${repo.owner}/${repo.repo}/blob/main/CONTRIBUTING.md#pull-request-rules)`;
}

async function comment(github, repo, number, body) {
  await github.rest.issues.createComment({ ...repo, issue_number: number, body });
}

async function closeWithComment(github, repo, number, body) {
  await comment(github, repo, number, body);
  await github.rest.pulls.update({ ...repo, pull_number: number, state: 'closed' });
}

async function listOpenPullRequests(github, repo) {
  return github.paginate(github.rest.pulls.list, { ...repo, state: 'open', per_page: 100 });
}

async function checkPullRequest({ github, context, core, vouchedText }) {
  const repo = context.repo;
  const pullRequest = context.payload.pull_request;
  const number = pullRequest.number;
  const author = pullRequest.user.login;

  if (isExempt(pullRequest)) {
    core.info(`#${number}: ${author} is a maintainer or bot; skipping.`);
    return;
  }

  const vouched = parseVouched(vouchedText).has(author.toLowerCase());
  const counts = ['opened', 'reopened'].includes(context.payload.action);
  if (counts && !vouched) {
    const open = await listOpenPullRequests(github, repo);
    const authored = open.filter((item) => item.user?.login === author).length;
    if (authored > OPEN_PULL_REQUEST_LIMIT) {
      core.info(`#${number}: ${author} has ${authored} open pull requests; closing.`);
      await closeWithComment(
        github,
        repo,
        number,
        `Thanks for the contribution. Each contributor can have at most ${OPEN_PULL_REQUEST_LIMIT} open pull requests, and you now have ${authored}, so this one is closed. Open it again once one of the others is merged or closed. See ${contributingLink(repo)}.`,
      );
      return;
    }
  }

  const problems = findDescriptionProblems(pullRequest.body);
  const labelled = labelNames(pullRequest).includes(LABELS.needsInfo.name);

  if (problems.length === 0) {
    if (labelled) {
      core.info(`#${number}: description complete; removing ${LABELS.needsInfo.name}.`);
      await github.rest.issues.removeLabel({ ...repo, issue_number: number, name: LABELS.needsInfo.name });
    }
    return;
  }

  if (labelled) {
    core.info(`#${number}: description still incomplete; already labelled.`);
    return;
  }

  core.info(`#${number}: description incomplete; labelling ${LABELS.needsInfo.name}.`);
  await addLabel(github, repo, number, LABELS.needsInfo);
  await comment(
    github,
    repo,
    number,
    [
      'Thanks for the pull request. Before it can be reviewed, please edit its description:',
      '',
      ...problems.map((problem) => `- ${problem}`),
      '',
      `It will be closed if it stays incomplete for ${NEEDS_INFO_IDLE_DAYS} days without activity. See ${contributingLink(repo)}.`,
    ].join('\n'),
  );
}

async function applySweepAction(github, repo, number, action) {
  switch (action) {
    case 'close-needs-info':
      await closeWithComment(
        github,
        repo,
        number,
        `Closing because the description has been incomplete for ${NEEDS_INFO_IDLE_DAYS} days without activity. Complete it and open the pull request again.`,
      );
      break;
    case 'label-needs-rebase':
      await addLabel(github, repo, number, LABELS.needsRebase);
      await comment(
        github,
        repo,
        number,
        `This pull request conflicts with its base branch. Please rebase it. It will be closed if it still conflicts after ${NEEDS_REBASE_IDLE_DAYS} days without activity.`,
      );
      break;
    case 'close-needs-rebase':
      await closeWithComment(
        github,
        repo,
        number,
        `Closing because this pull request has conflicted with its base branch for ${NEEDS_REBASE_IDLE_DAYS} days without activity. Rebase it and open it again.`,
      );
      break;
    case 'unlabel-needs-rebase':
      await github.rest.issues.removeLabel({ ...repo, issue_number: number, name: LABELS.needsRebase.name });
      break;
    default:
      break;
  }
}

async function sweepPullRequests({ github, context, core, vouchedText, now = new Date() }) {
  const repo = context.repo;
  const vouchedLogins = parseVouched(vouchedText);
  const open = await listOpenPullRequests(github, repo);

  for (const pullRequest of open) {
    if (isExempt(pullRequest)) continue;
    const number = pullRequest.number;
    const facts = {
      labels: labelNames(pullRequest),
      updatedAt: pullRequest.updated_at,
      vouched: vouchedLogins.has(pullRequest.user.login.toLowerCase()),
      mergeable: null,
      now,
    };

    let action = decideSweepAction(facts);
    if (action === 'none' && !facts.vouched) {
      const { data } = await github.rest.pulls.get({ ...repo, pull_number: number });
      action = decideSweepAction({ ...facts, mergeable: data.mergeable });
    }

    core.info(`#${number}: ${action}`);
    await applySweepAction(github, repo, number, action);
  }
}

module.exports = {
  checkPullRequest,
  decideSweepAction,
  findDescriptionProblems,
  parseVouched,
  readVouched,
  sweepPullRequests,
};
