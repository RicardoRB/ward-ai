run(() => {
  step1(() => {
    step2(() => {
      step3(() => {
        step4(() => {
          step5(() => {
            step6(() => {
              step7(() => {
                step8(() => {
                  step9(() => {
                    work();
                  });
                });
              });
            });
          });
        });
      });
    });
  });
});
const names = list.map((item) => item.name);
// run(() => {   step1(() => {     step2(() => {       step3(() => {         step4(() => {           step5(() => {             step6(() => {               step7(() => {                 step8(() => {                   step9(() => {                     step10(() => {                       work();                     });                   });                 });               });             });           });         });       });     });   }); }); 
const text = 'run(() => {   step1(() => {     step2(() => {       step3(() => {         step4(() => {           step5(() => {             step6(() => {               step7(() => {                 step8(() => {                   step9(() => {                     step10(() => {                       work();                     });                   });                 });               });             });           });         });       });     });   }); }); ';
