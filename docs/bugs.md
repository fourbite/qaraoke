# Bugs

All open bugs are in the [Bugs view](https://github.com/orgs/fourbite/projects/2/views/6) of the board.
An issue shows there when its type is Bug. The issue forms set that; when you open one by hand, set it
yourself.

บั๊กที่ยังไม่ปิดดูได้ที่ [มุมมอง Bugs](https://github.com/orgs/fourbite/projects/2/views/6)
แจ้งปัญหาได้ที่ [Issues](https://github.com/fourbite/qaraoke/issues/new/choose) หรือ qaraoke@fourbite.dev

## How urgent it is

Judge by what it does to the singing, not by how hard it is to fix.

| Priority | What happens | When it is fixed |
|---|---|---|
| **Urgent** | The app closes or hangs, no song can be sung, or something the user saved is lost | Before any other work |
| **High** | Words and music do not stay together, the sound breaks up, Thai text is wrong, or a main action does not work | Before the next release |
| **Medium** | Annoying, but people can go on singing | In the planned version |
| **Low** | Small or rare | When there is time |

A bug that only some songs or some computers show is judged by what those people see. Say in the issue
how often it happens.

## Before a release

**No Urgent or High bug is open.** This holds for every release, also for 0.1. When one cannot be fixed
in time, the part that causes it is left out or turned off, or the release waits. Lowering the priority
to get a release out is not a way around this.

Medium and Low bugs that people will notice go on the page of [known problems](known-problems.md), which the
release notes link to.

## What happens to a report

1. Someone reads it, sets the priority and the version, and asks for what is missing.
2. A bug that is already known is closed as a duplicate, with a link to the first one. Reports with the
   same problem code, such as `QK-7F3A`, are about the same place in the code.
3. The fix comes with a test that fails without it.

A report by email or on Discord becomes an issue without the person's name, address or songs. A song file that makes the
app close is handled in private, as [SECURITY.md](../SECURITY.md) says, and is Urgent. Private reports are
not in the Bugs view, but they count before a release.
