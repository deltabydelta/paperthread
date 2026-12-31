# Privacy of the browser button

This page is about "Import to Paperthread", the button for Chrome and Brave. It brings the PDF of a web page into Paperthread, a
free program on your own computer.

## What it reads

Nothing, until you press it. Then it reads the page in front of you once: its address, its title, the addresses of its PDFs, and
the PDF that you import. It asks Paperthread for the names of your projects, so that you can choose one.

## Where it goes

The PDF, its name and your choice go to Paperthread on the same computer, which saves them in your knowledge folder. There is no
server, no account, no statistics and no advertising. Nobody else gets anything, and nothing is sold.

The page fetches the PDF from its own site, as it does when you click a link there, so the site knows that you are logged in. The
button never sees your password or your cookies.

## What it keeps

The address of the project that you chose last, inside your browser, so that it is chosen the next time. It goes away when you
remove the button.

## The three rights that it asks for

- `activeTab`: to look at the page in front of you, and only after you press the button.
- `scripting`: to run the few lines there that find the PDF and read it.
- `nativeMessaging`: to hand the PDF to Paperthread on your computer.

The use of information received from Google APIs will adhere to the Chrome Web Store User Data Policy, including the Limited Use
requirements.

## What Paperthread does with a paper

Paperthread can ask an AI model of your choice about a paper when you talk about it. The button never does that. Its
[README](../README.md#privacy) says what goes to that model.

## Questions

Open an [issue](https://github.com/deltabydelta/paperthread/issues). The code of the button is in the folder
[extension](../extension). Changes of this page are listed in its history on GitHub.

Last changed on 30 December 2026.
