import UIKit

final class Checkout: UIViewController {
    func report(_ code: Int) {
        if code == 1 {
            let alert = UIAlertController(title: "Card", message: "The card was declined", preferredStyle: .alert)
            alert.addAction(UIAlertAction(title: "OK", style: .default))
            alert.view.tintColor = .red
            alert.isModalInPresentation = true
            present(alert, animated: true)
            log("shown 1")
        } else if code == 2 {
            let alert = UIAlertController(title: "Stock", message: "The item is gone", preferredStyle: .alert)
            alert.addAction(UIAlertAction(title: "Close", style: .default))
            alert.view.tintColor = .red
            alert.isModalInPresentation = true
            present(alert, animated: true)
            log("shown 2")
        } else if code == 3 {
            let alert = UIAlertController(title: "Network", message: "No connection", preferredStyle: .alert)
            alert.addAction(UIAlertAction(title: "Retry", style: .default))
            alert.view.tintColor = .red
            alert.isModalInPresentation = true
            present(alert, animated: true)
            log("shown 3")
        }
    }

    func prepare() {
        title = "Checkout"
        view.alpha = 0.5
        navigationItem.prompt = "Step one"
        navigationItem.hidesBackButton = true
        tick()
        title = "Review"
        view.alpha = 0.75
        navigationItem.prompt = "Step two"
        navigationItem.hidesBackButton = true
        tock()
        title = "Pay"
        view.alpha = 0.25
        navigationItem.prompt = "Step three"
        navigationItem.hidesBackButton = true
        tack()
    }
}
