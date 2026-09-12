/* quiz.js — widget de quiz reutilizável.
   Uso:
     <div class="quiz" data-title="Quiz: nome">
       <div class="quiz-q" data-answer="B">
         <p class="stem">Pergunta?</p>
         <button class="quiz-opt">A) resposta</button>
         <button class="quiz-opt">B) resposta</button>
         <button class="quiz-opt">C) resposta</button>
         <p class="quiz-feedback"></p>
       </div>
     </div>
   data-answer é a letra (A/B/C/D) da opção correta.
   Cada opção DEVE ter o mesmo número de palavras e caracteres (sem dicas na formatação). */

(function () {
  document.querySelectorAll(".quiz-q").forEach(function (q) {
    var answer = q.dataset.answer;
    var opts = q.querySelectorAll(".quiz-opt");
    var fb = q.querySelector(".quiz-feedback");

    opts.forEach(function (btn, i) {
      btn.addEventListener("click", function () {
        var letter = String.fromCharCode(65 + i); // A, B, C...
        opts.forEach(function (b) { b.disabled = true; });
        if (letter === answer) {
          btn.classList.add("correct");
          fb.textContent = "✓ Certo.";
          fb.className = "quiz-feedback ok";
        } else {
          btn.classList.add("wrong");
          opts.forEach(function (b) {
            if (String.fromCharCode(65 + Array.prototype.indexOf.call(opts, b)) === answer) {
              b.classList.add("correct");
            }
          });
          fb.textContent = "✗ Errado. A resposta certa é " + answer + ".";
          fb.className = "quiz-feedback bad";
        }
      });
    });
  });
})();
